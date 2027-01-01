"The rows of §34.3 on answer plans whose governed block is the body of a child: what a plan is made of
and where it may go (F-34.3-709, F-34.3-712, F-34.3-721), which exceptions an entry selects
(F-34.3-713 to F-34.3-720), how often it applies (F-34.3-711, F-34.3-722), and what stands beside it: a
collection's other callbacks (F-34.3-710), handlers inside (F-34.3-724) and children (F-34.3-725). The
plans of transactions are ConformanceAnsweredTransactionTest's.

skip:under: is the usual arrangement: a future whose body signals an exception of a class where #skip is
on offer. It answers #skipped when the plan has applied, and how the offer lapsed when not. The
failures are ConformancePlanFailure, ConformancePlanSubfailure below it and ConformancePlanLeafFailure
below that; only the first and the last have an escape schema."
Class {
	#name : #ConformanceAnswerPlanTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceAnswerPlanTest class >> skip: aClass [
	"Class-side, so that a child need not capture the test case."
	^ [ aClass signal. #wentOn ] withRestart: #skip offering: #() do: [ #skipped ]
]

{ #category : #fixtures }
ConformanceAnswerPlanTest class >> chooseFor: aClass [
	"A signal of aClass where two restarts are on offer, each answering its name."
	^ [ [ aClass signal. #wentOn ] withRestart: #first offering: #() do: [ #first ] ]
		withRestart: #second offering: #() do: [ #second ]
]

{ #category : #fixtures }
ConformanceAnswerPlanTest class >> skipEachInto: aLog [
	"What a signal of each of the three failures answers, as far as it goes."
	{ ConformancePlanFailure. ConformancePlanSubfailure. ConformancePlanLeafFailure } do: [ :class |
		self logEntry: (self skip: class) in: aLog ]
]

{ #category : #fixtures }
ConformanceAnswerPlanTest >> resultOf: aFuture [
	"The value of aFuture, or the disposition of the offer that lapsed with its failure, #noOffer when
	it carries none."
	| outcome offer |
	outcome := aFuture awaitOutcome.
	outcome isSucceeded ifTrue: [ ^ outcome value ].
	offer := outcome failureDescription lapsedOffer.
	^ offer isNil ifTrue: [ #noOffer ] ifFalse: [ offer disposition ]
]

{ #category : #fixtures }
ConformanceAnswerPlanTest >> skip: aClass under: aPlan [
	^ self resultOf: ([ ConformanceAnswerPlanTest skip: aClass ] futureAnswering: aPlan)
]

{ #category : #fixtures }
ConformanceAnswerPlanTest >> choiceFor: aClass under: aPlan [
	^ self resultOf: ([ ConformanceAnswerPlanTest chooseFor: aClass ] futureAnswering: aPlan)
]

{ #category : #fixtures }
ConformanceAnswerPlanTest >> does: aPlan select: selected not: others [
	"Whether a signal of each class in selected is answered and one of each in others is not."
	selected do: [ :each |
		self assert: #skipped equals: (self skip: each under: aPlan) ].
	others do: [ :each |
		self assert: #unanswered equals: (self skip: each under: aPlan) ]
]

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

{ #category : #'tests - children' }
ConformanceAnswerPlanTest >> testAGovernedChildRunsAsAnyOther [
	"§19.12.6: a plan 'is descriptive'. Where nothing is signalled, every operation does under a plan what
	it does without one: the block has its own arguments, snapshots and a ChildAuthority among them, and
	the child's chain of activations ends at its own body (§28.1)."
	| plan chain seen var total |
	plan := AnswerPlan on: ZeroDivide choose: #skip with: #().
	total := 5.
	chain := [ | var size var context |
		size := 0.
		context := thisContext.
		[ context isNil ] whileFalse: [ size := size + 1. context := context sender ].
		size ].
	self assert: 1 equals: (chain futureAnswering: plan) value.
	self assert: 1 equals: (Task execute: chain answering: plan) value.
	self assert: 1 equals: (TaskScope run: [ :scope | (scope fork: chain answering: plan) value ]).
	self assert: 5 equals: ([ total ] futureUnder: #(total) asCapturePlan , plan) value.
	self assert: 5 equals: (Task execute: [ total ] under: plan , #(total) asCapturePlan) value.
	self assert: 5 equals: (TaskScope run: [ :scope |
		(scope fork: [ :authority | (authority isKindOf: ChildAuthority) ifTrue: [ total ] ] under: plan , #(total) asCapturePlan) value ]).
	self assert: #(1 2) asArray equals: (TaskScope run: [ :scope |
		(scope forkAll: { [ 1 ]. [ 2 ] } under: plan) collect: [ :each | each value ] ]).
	seen := [ | senders |
		senders := { 7. 8 } parallelCollect: [ :i | thisContext sender isNil -> i ] answering: plan.
		{ 7. 8 } parallelDo: [ :i | i ] answering: plan.
		#(7 8) parallelDo: [ :i | i ] answering: plan.
		{ senders.
			#(7 8) parallelCollect: [ :i :authority | (authority isKindOf: ChildAuthority) -> i ] under: plan asCapturePlan.
			{ 1. 2. 3 } parallelReduceFixed: [ :a :b | a + b ] initial: 0 answering: plan.
			#(1 2 3) parallelReduce: [ :a :b | a + b ] initial: 0 answering: plan.
			(1 to: 3) parallelCollect: [ :i | i + 1 ] answering: plan.
			#(1 2) parallelReduceFixed: [ :a :b :authority | a + b ] initial: 0 under: plan asCapturePlan } ].
	{ seen value. Transaction atomic: seen } do: [ :each |
		self assert: { true -> 7. true -> 8 } equals: (each at: 1).
		self assert: { true -> 7. true -> 8 } equals: (each at: 2).
		self assert: { 6. 6 } equals: { each at: 3. each at: 4 }.
		self assert: #(2 3 4) asArray equals: (each at: 5) asArray.
		self assert: 3 equals: (each at: 6) ].
	self assert: #(1) asArray equals: ((#(1)
		parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ]
		answering: plan) at: 1)
]

{ #category : #'tests - children' }
ConformanceAnswerPlanTest >> testATestBeginsWhenNothingElseRuns [
	"The harness, on which every comparison of the ledger's counts rests: a child that goes on when the test before has
	ended is gone, and with it its record, once setUp has returned. It goes on until it has been counted: with several
	workers it could end before."
	| alone straggler flag |
	TestCase isServed ifTrue: [ self skip: 'in a served image others work beside the tests' ].
	alone := self childrenOf: self ledgerFootprint.
	flag := SharedStorage size: 1 initial: 0.
	straggler := [
		[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ].
		1 to: 300 do: [ :i | Processor yield ].
		#ended ] future.
	self assert: alone + 1 equals: (self childrenOf: self ledgerFootprint).
	flag at: 1 put: 1.
	self setUp.
	self deny: straggler isPending.
	self assert: alone equals: (self childrenOf: self ledgerFootprint)
]

{ #category : #'tests - children' }
ConformanceAnswerPlanTest >> testWhoTakesNoPlan [
	"§19.12.6 names the operations that take a plan. A safe callable and a generator are none of them
	(ADR-041 G), and answering: takes nothing but a plan, an imitation as little (§28.2)."
	| plan imitation before |
	plan := AnswerPlan on: ZeroDivide choose: #skip with: #().
	imitation := AnswerPlan basicNew.
	before := self childrenOf: self ledgerFootprint.
	self should: [ [ 1 ] asSafeCallableUnder: plan ] raise: InvalidCapture.
	self should: [ [ 1 ] asSafeCallableUnder: #(total) asCapturePlan , plan ] raise: InvalidCapture.
	self should: [ Generator on: [ :yielder | yielder yield: 1 ] under: plan ] raise: InvalidCapture.
	{ nil. #skip. #(skip). plan asCapturePlan. imitation } do: [ :other |
		{ [ [ 1 ] futureAnswering: other ].
			[ Task execute: [ 1 ] answering: other ].
			[ #(1) parallelCollect: [ :i | i ] answering: other ].
			[ #(1) parallelReduceFixed: [ :a :b | a ] initial: 0 answering: other ] } do: [ :each |
				self assert: (self isRefused: each) ].
		"The refusal is the body's to handle; one that left it would fail the scope."
		self assert: (TaskScope run: [ :scope |
			self isRefused: [ scope fork: [ 1 ] answering: other ] ]) ].
	self assert: (self isRefused: [ imitation entries ]).
	self assert: before equals: (self childrenOf: self ledgerFootprint)
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testAClassSelectsItsSubclasses [
	<conforms: 'F-34.3-713'>
	"§19.12.6: 'An exception class selects itself and its subclasses, as a handler for that class does.'"
	self
		does: (AnswerPlan on: ConformancePlanFailure choose: #skip with: #())
		select: { ConformancePlanFailure. ConformancePlanSubfailure. ConformancePlanLeafFailure }
		not: { Error. ZeroDivide }.
	self
		does: (AnswerPlan on: ConformancePlanSubfailure choose: #skip with: #())
		select: { ConformancePlanSubfailure. ConformancePlanLeafFailure }
		not: { ConformancePlanFailure. ZeroDivide }.
	self
		does: (AnswerPlan onEveryExceptionChoose: #skip with: #())
		select: { ConformancePlanLeafFailure. Error. ZeroDivide }
		not: #()
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testASubclassDefinedLaterIsSelected [
	<conforms: 'F-34.3-714'>
	"§19.12.6: 'A subclass that is defined after the plan was constructed is selected as well'."
	| plan exact later |
	plan := AnswerPlan on: ConformancePlanFailure choose: #skip with: #().
	exact := AnswerPlan onExactly: ConformancePlanFailure choose: #skip with: #().
	later := Behavior primDefine: {
		#name -> ('LaterFailure' , (Array new: 1) objectId printString) asSymbol.
		#superclass -> #ConformancePlanFailure }.
	later privateSealDefined.
	later primBind.
	self does: plan select: { later } not: { ZeroDivide }.
	self does: exact select: { ConformancePlanFailure } not: { later }
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testASetSelectsItsClassesAndOrderDecides [
	<conforms: 'F-34.3-715'>
	"§19.12.6: 'A set of classes selects what any of its classes selects', and 'Entries whose selectors
	overlap are distinguished by plan order alone.'"
	| general special |
	self
		does: (AnswerPlan on: ZeroDivide , ConformancePlanSubfailure choose: #skip with: #())
		select: { ZeroDivide. ConformancePlanSubfailure. ConformancePlanLeafFailure }
		not: { ConformancePlanFailure. KeyNotFound }.
	general := AnswerPlan on: ConformancePlanFailure choose: #first with: #().
	special := AnswerPlan on: ConformancePlanLeafFailure choose: #second with: #().
	self assert: #first equals: (self choiceFor: ConformancePlanLeafFailure under: general , special).
	self assert: #second equals: (self choiceFor: ConformancePlanLeafFailure under: special , general).
	self assert: #first equals: (self choiceFor: ConformancePlanSubfailure under: special , general)
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testATagSelectsItsClassAlone [
	<conforms: 'F-34.3-716'>
	"§19.12.6: 'A schema tag selects the exact class of its schema and no subclass', and the form for it
	'is rejected for a class without an established schema.'"
	self
		does: (AnswerPlan onTagOf: ConformancePlanFailure choose: #skip with: #())
		select: { ConformancePlanFailure }
		not: { ConformancePlanSubfailure. ConformancePlanLeafFailure. Error }.
	self assert: (self isRefused: [ AnswerPlan onTagOf: ConformancePlanSubfailure choose: #skip with: #() ])
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testAnExactClassSelectsItselfAlone [
	<conforms: 'F-34.3-717'>
	"§19.12.6: 'An exact class selects that class and no subclass', whether or not it has a schema."
	self
		does: (AnswerPlan onExactly: ConformancePlanFailure choose: #skip with: #())
		select: { ConformancePlanFailure }
		not: { ConformancePlanSubfailure. Error }.
	self
		does: (AnswerPlan onExactly: ConformancePlanSubfailure choose: #skip with: #())
		select: { ConformancePlanSubfailure }
		not: { ConformancePlanLeafFailure. ConformancePlanFailure }
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testAPlanDerivedFromALapsedOffer [
	<conforms: 'F-34.3-718'>
	"§19.12.11: 'Its entry selects the exact class of the signaled exception: by its tag where that class
	has an established schema, and otherwise by the class reference that the failure summary carries'. The
	offers of the other classes list the same name."
	| offerOf var plan var entry |
	offerOf := [ :class |
		([ ConformanceAnswerPlanTest skip: class ] future awaitOutcome) failureDescription lapsedOffer ].
	plan := (offerOf value: ConformancePlanSubfailure) planChoosing: #skip.
	self assert: 1 equals: plan entries size.
	entry := plan entries first.
	self assert: #exactly equals: entry selectorKind.
	self assert: entry selector == ConformancePlanSubfailure.
	self
		does: plan
		select: { ConformancePlanSubfailure }
		not: { ConformancePlanLeafFailure. ConformancePlanFailure. ZeroDivide }.
	plan := (offerOf value: ConformancePlanFailure) planChoosing: #skip with: #().
	entry := plan entries first.
	self assert: #tag equals: entry selectorKind.
	self assert: entry selector == (ExceptionEscapeSchema for: ConformancePlanFailure).
	self does: plan select: { ConformancePlanFailure } not: { ConformancePlanSubfailure. ZeroDivide }.
	"A name that is not on offer, and arguments that do not fit, make no plan."
	self assert: (self isRefused: [ (offerOf value: ZeroDivide) planChoosing: #other ]).
	self assert: (self isRefused: [ (offerOf value: ZeroDivide) planChoosing: #skip with: { 1 } ])
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testAClassWithoutASchemaIsSelected [
	<conforms: 'F-34.3-719'>
	"§19.12.6: 'A class is selected whether or not it has an established schema.' What its offer says of
	it is the fallback, which names the class (§19.12.3)."
	| offer |
	offer := ([ ConformanceAnswerPlanTest skip: ConformancePlanSubfailure ] future awaitOutcome) failureDescription lapsedOffer.
	self assert: offer summary isFallback.
	self assert: offer summary exceptionClass == ConformancePlanSubfailure.
	{ ConformancePlanSubfailure. ConformancePlanFailure. Error } do: [ :class |
		self
			assert: #skipped
			equals: (self skip: ConformancePlanSubfailure under: (AnswerPlan on: class choose: #skip with: #())) ]
]

{ #category : #'tests - selection' }
ConformanceAnswerPlanTest >> testMatchingRunsNoApplicationCode [
	<conforms: 'F-34.3-720'>
	"§19.12.6: 'A handles:, isKindOf:, or inheritsFrom: method and any other predicate of the application
	are not consulted.' The witness notes each of them, and is selected although it answers no."
	{ AnswerPlan on: ConformancePlanWitness choose: #skip with: #().
		AnswerPlan on: Error choose: #skip with: #().
		(AnswerPlan on: ZeroDivide , ConformancePlanFailure choose: #skip with: #())
			, (AnswerPlan onExactly: ConformancePlanWitness choose: #skip with: #()) } do: [ :plan |
				self
					assert: { #skipped. #skipped }
					equals: (#(1 2) parallelCollect: [ :i | ConformanceAnswerPlanTest skip: ConformancePlanWitness ] answering: plan).
				self
					assert: #skipped
					equals: (Transaction atomic: [ ConformanceAnswerPlanTest skip: ConformancePlanWitness ] answering: plan) ].
	self assert: 0 equals: (RuntimeDiagnostics checkpointTrace count: [ :each | each == #applicationAsked ])
]

{ #category : #'tests - application' }
ConformanceAnswerPlanTest >> testABoundIsOfOneEvaluation [
	<conforms: 'F-34.3-711'>
	"§19.12.6: 'Applications are counted per evaluation of the governed block'. Each callback, and each
	transaction, has the whole bound; the third signal of one is not answered."
	| twice plan three |
	plan := AnswerPlan on: ZeroDivide choose: #skip with: #() times: 2.
	twice := { #skipped. #skipped }.
	self
		assert: { twice. twice. twice }
		equals: (#(1 2 3) parallelCollect: [ :i |
			{ ConformanceAnswerPlanTest skip: ZeroDivide. ConformanceAnswerPlanTest skip: ZeroDivide } asReadOnlyCopy ]
				answering: plan).
	2 timesRepeat: [
		self
			assert: twice
			equals: (Transaction atomic: [
				{ ConformanceAnswerPlanTest skip: ZeroDivide. ConformanceAnswerPlanTest skip: ZeroDivide } ] answering: plan) ].
	three := SharedStorage size: 1 initial: 0.
	self assert: #unanswered equals: (self resultOf: ([
		1 to: 3 do: [ :i |
			ConformanceAnswerPlanTest skip: ZeroDivide.
			three at: 1 put: i ] ] futureAnswering: plan)).
	self assert: 2 equals: (three at: 1)
]

{ #category : #'tests - application' }
ConformanceAnswerPlanTest >> testABoundCountsAcrossTheClassesOfAnEntry [
	<conforms: 'F-34.3-722'>
	"§19.12.6: 'An entry has one bound, however many classes it selects, and its applications to
	different classes count against that bound.' The next entry has a bound of its own."
	| bounded two three |
	bounded := AnswerPlan on: ConformancePlanFailure choose: #skip with: #() times: 2.
	two := self newLog.
	self
		assert: #unanswered
		equals: (self resultOf: ([ ConformanceAnswerPlanTest skipEachInto: two ] futureAnswering: bounded)).
	self assert: #(#skipped #skipped) asArray equals: (self entriesOf: two).
	three := self newLog.
	self resultOf: ([ ConformanceAnswerPlanTest skipEachInto: three ]
		futureAnswering: bounded , (AnswerPlan on: Error choose: #skip with: #())).
	self assert: #(#skipped #skipped #skipped) asArray equals: (self entriesOf: three)
]

{ #category : #'tests - application' }
ConformanceAnswerPlanTest >> testAnEntryAppliesWhereItsAnswerFits [
	"§19.12.6, 'Application': the offer lists the name, and the arguments satisfy the declaration in
	number and kind. An entry that does not fit is passed over, and so is one whose argument the
	declaration of the restart in force refuses though another entry's fits."
	| use |
	use := [ :plan | self resultOf: ([
			[ ZeroDivide signal. #wentOn ]
				withRestart: #use
				offering: { #count -> #scalar. #name -> { #optional. #immutableText } }
				do: [ :count :name | { count. name } asReadOnlyCopy ] ] futureAnswering: plan) ].
	{ { 1 }. { 1. 'one'. 2 }. { 1. 2 }. { 'one'. 1 }. #() } do: [ :arguments | | plan |
		plan := AnswerPlan on: ZeroDivide choose: #use with: arguments.
		self assert: #unanswered equals: (use value: plan).
		self
			assert: { 3. nil }
			equals: (use value: plan , (AnswerPlan on: ZeroDivide choose: #use with: { 3. nil })) asArray ].
	self
		assert: { 1. 'one' }
		equals: (use value: (AnswerPlan on: ZeroDivide choose: #other with: { 1. 'one' })
			, (AnswerPlan on: ZeroDivide choose: #use with: { 1. 'one' })) asArray
]

{ #category : #fixtures }
ConformanceAnswerPlanTest class >> beneath: anInteger evaluate: aBlock [
	"The value of aBlock beneath anInteger restarts on offer, #r1 the outermost. Each answers its name."
	| var body |
	body := aBlock.
	anInteger to: 1 by: -1 do: [ :i | | inner name |
		inner := body.
		name := ('r' , i printString) asSymbol.
		body := [ inner withRestart: name offering: #() do: [ name ] ] ].
	^ body value
]

{ #category : #'tests - application' }
ConformanceAnswerPlanTest >> testAPlanFindsARestartThatTheDescriptionLeavesOut [
	"§19.12.3, §19.12.6: the limit on the number of restarts shortens the description alone. An entry names
	the outermost of 40. The rules of shadowing hold beyond the limit as before it: a local restart hides an
	offered one of its name further out, and of two on offer the inner one runs. Where no entry applies the
	description lists the 32 innermost, as without a plan."
	| choosing |
	choosing := [ :aName | AnswerPlan on: InvalidArgument choose: aName with: #() ].
	#(#r1 #r40) do: [ :name |
		self
			assert: name
			equals: (self resultOf: ([ ConformanceAnswerPlanTest beneath: 40 evaluate: [ InvalidArgument signal ] ]
				futureAnswering: (choosing value: name))) ].
	self
		assert: #unanswered
		equals: (self resultOf: ([
			[ [ ConformanceAnswerPlanTest beneath: 40 evaluate: [ InvalidArgument signal ] ]
				withRestart: #use do: [ #local ] ]
					withRestart: #use offering: #() do: [ #offered ] ] futureAnswering: (choosing value: #use))).
	self
		assert: #inner
		equals: (self resultOf: ([
			[ [ ConformanceAnswerPlanTest beneath: 40 evaluate: [ InvalidArgument signal ] ]
				withRestart: #use offering: #() do: [ #inner ] ]
					withRestart: #use offering: #() do: [ #outer ] ] futureAnswering: (choosing value: #use))).
	{ [ ConformanceAnswerPlanTest beneath: 40 evaluate: [ InvalidArgument signal ] ] future.
		[ ConformanceAnswerPlanTest beneath: 40 evaluate: [ InvalidArgument signal ] ]
			futureAnswering: (choosing value: #other) } do: [ :future | | offer |
				offer := future awaitOutcome failureDescription lapsedOffer.
				self assert: offer isTruncated.
				self assert: 32 equals: offer restarts size.
				self
					assert: { true. true. false. false }
					equals: (#(#r40 #r9 #r8 #r1) asArray collect: [ :each | offer includes: each ]) ]
]

{ #category : #'tests - application' }
ConformanceAnswerPlanTest >> testHandlersInsideComeFirst [
	<conforms: 'F-34.3-724'>
	"§19.12.6: 'Handlers within the block take precedence over it.' The entry's one application is left
	for the signal that no handler takes, the forwarded one of the third line among them."
	| plan |
	plan := AnswerPlan on: ZeroDivide choose: #skip with: #() times: 2.
	self
		assert: { #handled. #skipped. #skipped }
		equals: ([ {
			[ ConformanceAnswerPlanTest skip: ZeroDivide ] on: ZeroDivide do: [ :e | e return: #handled ].
			[ ConformanceAnswerPlanTest skip: ZeroDivide ] on: KeyNotFound do: [ :e | e return: #handled ].
			[ ConformanceAnswerPlanTest skip: ZeroDivide ] on: ZeroDivide do: [ :e | e pass ] } asReadOnlyCopy ]
				futureAnswering: plan) value asArray
]

{ #category : #'tests - application' }
ConformanceAnswerPlanTest >> testAPlanIsNotInherited [
	<conforms: 'F-34.3-725'>
	"§19.12.6: 'A child created within a governed block is governed only by a plan supplied at its own
	creation'. The creator's own signal is answered."
	| results |
	results := ([ | created |
		created := ([ ConformanceAnswerPlanTest skip: ZeroDivide ] future) awaitOutcome.
		{ created isFailed.
			created failureDescription lapsedOffer disposition.
			[ #(1) parallelCollect: [ :i | ConformanceAnswerPlanTest skip: ZeroDivide ]. #answered ]
				on: CollectionFailure
				do: [ :e | e return: #failed ].
			ConformanceAnswerPlanTest skip: ZeroDivide } asReadOnlyCopy ]
				futureAnswering: (AnswerPlan onEveryExceptionChoose: #skip with: #() times: 9)) value.
	self assert: { true. #unanswered. #failed. #skipped } equals: results asArray
]

{ #category : #'tests - children' }
ConformanceAnswerPlanTest >> testAnAnsweredCallbackCancelsNobody [
	<conforms: 'F-34.3-710'>
	"§19.12.6: 'Every invocation that fails to parse its line completes with the replacement entry. No
	sibling is cancelled, and the invoker runs no code while the operation is in progress.' The other
	callbacks wait until the second has been answered; one that was cancelled would end there."
	| answered results |
	answered := self newFlag.
	results := [ #(1 2 3) parallelCollect: [ :i |
			i = 2
				ifTrue: [ | value |
					value := [ ZeroDivide signal. #wentOn ]
						withRestart: #use
						offering: { #replacement -> #completedValue }
						do: [ :given | given ].
					answered at: 1 put: 1.
					value ]
				ifFalse: [
					ConformanceStructuredCase waitForFlag: answered.
					i ] ]
			answering: (AnswerPlan on: ZeroDivide choose: #use with: { 1 -> 2 }) ]
		on: ConformancePlanWitness , Exception
		do: [ :e | Checkpoint reach: #invokerAsked. e pass ].
	self assert: { 1. 1 -> 2. 3 } equals: results.
	self assert: 0 equals: (RuntimeDiagnostics checkpointTrace count: [ :each |
		each == #invokerAsked or: [ each == #applicationAsked ] ])
]

{ #category : #'tests - children' }
ConformanceAnswerPlanTest >> testEveryOperationThatCreatesChildrenTakesAPlan [
	"§19.12.6: 'The same answer-plan facility must be available to futures, tasks, structured forks,
	parallel collection and reduction operations'. under: takes the plan with other requests."
	| plan skip |
	plan := AnswerPlan on: ZeroDivide choose: #skip with: #() times: 9.
	skip := [ ConformanceAnswerPlanTest skip: ZeroDivide ].
	self assert: #skipped equals: (skip futureAnswering: plan) value.
	self assert: #skipped equals: (skip futureUnder: plan asCapturePlan) value.
	self assert: #skipped equals: (Task execute: skip answering: plan) value.
	self assert: #skipped equals: (TaskScope run: [ :scope | (scope fork: skip answering: plan) value ]).
	self
		assert: { #skipped. #skipped }
		equals: (#(1 2) parallelCollect: [ :i | ConformanceAnswerPlanTest skip: ZeroDivide ] answering: plan).
	#(1 2) parallelDo: [ :i | ConformanceAnswerPlanTest skip: ZeroDivide ] answering: plan.
	self
		assert: #skipped
		equals: (#(1 2 3) parallelReduce: [ :a :b | ConformanceAnswerPlanTest skip: ZeroDivide ] initial: 0 answering: plan).
	self
		assert: #skipped
		equals: (#(1 2 3) parallelReduceFixed: [ :a :b | ConformanceAnswerPlanTest skip: ZeroDivide ] initial: 0 answering: plan)
]

{ #category : #'tests - children' }
ConformanceAnswerPlanTest >> testAPlanWhoseArgumentMayNotGoIsRefused [
	<conforms: 'F-34.3-709'>
	"§19.12.6: 'inadmissible arguments reject the creation before acceptance'. The body of no child has
	run, and the ledger knows of none. That the plan itself is not the matter shows the transaction,
	which takes it (§19.12.6: it 'crosses no process boundary')."
	| plan before run |
	plan := (AnswerPlan on: ZeroDivide choose: #skip with: #())
		, (AnswerPlan on: KeyNotFound choose: #skip with: { Array new: 1 }).
	before := self childrenOf: self ledgerFootprint.
	run := [ Checkpoint reach: #bodyRan ].
	{ [ run futureAnswering: plan ].
		[ Task execute: run answering: plan ].
		[ #(1 2) parallelCollect: [ :i | Checkpoint reach: #bodyRan ] answering: plan ].
		[ #(1 2) parallelDo: [ :i | Checkpoint reach: #bodyRan ] answering: plan ].
		[ #(1 2) parallelReduce: [ :a :b | Checkpoint reach: #bodyRan ] initial: 0 answering: plan ].
		[ (SharedStorage size: 1 initial: nil) at: 1 put: plan ] } do: [ :each |
			self assert: #BoundaryViolation equals: (ConformanceStructuredCase faultOf: each) ].
	self
		assert: #BoundaryViolation
		equals: (TaskScope run: [ :scope |
			ConformanceStructuredCase faultOf: [ scope fork: run answering: plan ] ]).
	self assert: 0 equals: (RuntimeDiagnostics checkpointTrace count: [ :each | each == #bodyRan ]).
	self assert: before equals: (self childrenOf: self ledgerFootprint).
	self
		assert: #skipped
		equals: (Transaction atomic: [ ConformanceAnswerPlanTest skip: ZeroDivide ] answering: plan)
]

{ #category : #'tests - one name' }
ConformanceAnswerPlanTest >> testOneNameForAnOfferedAndALocalRestart [
	"§19.12.3, 'Shadowing, filtering, and binding', for the plan's half of F-34.3-691 to F-34.3-694; that
	of the live answer is the channels'. A local restart inside hides the name (691), once its extent has
	ended the outer one is offered (692), an offered one inside is listed once, whatever lies outside,
	and is the one that runs (693, 694)."
	| plan var failure |
	plan := AnswerPlan on: InvalidArgument choose: #use with: #().
	failure := ([ [ [ InvalidArgument signal ] withRestart: #use do: [ Checkpoint reach: #blockRan ] ]
			withRestart: #use offering: #() do: [ Checkpoint reach: #blockRan ] ]
				futureAnswering: plan) awaitOutcome failureDescription.
	self assert: failure lapsedOffer isNil.
	failure := ([ [ [ [ InvalidArgument signal ] withRestart: #use do: [ Checkpoint reach: #blockRan ] ]
			withRestart: #use offering: #() do: [ Checkpoint reach: #blockRan ] ]
				withRestart: #other offering: #() do: [ Checkpoint reach: #blockRan ] ]
					futureAnswering: plan) awaitOutcome failureDescription.
	self assert: #(#other) asArray equals: (failure lapsedOffer restarts collect: [ :each | each name ]).
	self assert: 0 equals: (RuntimeDiagnostics checkpointTrace count: [ :each | each == #blockRan ]).
	self assert: #outer equals: ([ [ [ #ended ] withRestart: #use do: [ #inner ].
			InvalidArgument signal ]
				withRestart: #use offering: #() do: [ #outer ] ] futureAnswering: plan) value.
	self assert: #inner equals: ([ [ [ InvalidArgument signal ] withRestart: #use offering: #() do: [ #inner ] ]
			withRestart: #use do: [ #outer ] ] futureAnswering: plan) value.
	self assert: #inner equals: ([ [ [ InvalidArgument signal ] withRestart: #use offering: #() do: [ #inner ] ]
			withRestart: #use offering: #() do: [ #outer ] ] futureAnswering: plan) value.
	failure := [ [ [ InvalidArgument signal ] withRestart: #use offering: #() do: [ #inner ] ]
			withRestart: #use do: [ #outer ] ] future awaitOutcome failureDescription.
	self assert: 1 equals: failure lapsedOffer restarts size
]

{ #category : #'tests - cancellation' }
ConformanceAnswerPlanTest >> testAPlanInACancellationsCleanup [
	"§19.12.7, §8.4, the plan's half of F-34.3-687: a cleanup block that a cancellation runs has an offer
	point, with the restarts of the cleanup block alone. An entry that applies lets the block go on; one
	that names a restart from before the cancellation does not apply, and the offer lapses."
	#(#(#inside #answered) #(#outside #lapsed)) do: [ :row | | log ready task |
		log := self newLog.
		ready := self newFlag.
		task := Task
			execute: [ [ [ ready at: 1 put: 1. ConformanceStructuredCase spinUntilCancelled ]
				ensure: [
					[ [ InvalidArgument signal ] withRestart: #inside offering: #() do: [ #answered ] ]
						ensure: [ ConformanceStructuredCase logEntry: #left in: log ].
					ConformanceStructuredCase logEntry: #answered in: log ] ]
						withRestart: #outside offering: #() do: [ ConformanceStructuredCase logEntry: #outside in: log ] ]
			answering: (AnswerPlan on: InvalidArgument choose: (row at: 1) with: #()).
		self waitUntil: [ (ready at: 1) = 1 ].
		task cancel.
		self settle: task observation.
		(row at: 2) == #answered
			ifTrue: [
				self assert: #(#left #answered) asArray equals: (self entriesOf: log).
				self assert: task observation isCancelled ]
			ifFalse: [ | offer |
				self assert: #(#left) asArray equals: (self entriesOf: log).
				offer := task observation awaitOutcome failureDescription lapsedOffer.
				self assert: #unanswered equals: offer disposition.
				self assert: #(#inside) asArray equals: (offer restarts collect: [ :each | each name ]) ] ]
]

{ #category : #'tests - transfer results' }
ConformanceAnswerPlanTest >> testAnAnsweredCallbackHandsOverAUnit [
	<conforms: 'F-34.3-338'>
	"§11.9.8, §34.3: 'a callback whose signal the plan answers completing with a transfer result that its
	restart builds in the callback, no sibling cancelled, the invoker running no code, and the handoff
	delivering every unit in input-position order'. The others build theirs once the second has been
	answered; one that was cancelled would not."
	| before answered roots after |
	before := self ledgerFootprint.
	answered := self newFlag.
	roots := [ #(10 20 30)
		parallelCollectTransfer: [ :each |
			each = 20
				ifTrue: [
					[ ZeroDivide signal. TransferResult build: [ Array with: #wentOn ] ]
						withRestart: #use
						offering: { #replacement -> #scalar }
						do: [ :value |
							answered at: 1 put: 1.
							TransferResult build: [ Array with: value ] ] ]
				ifFalse: [
					ConformanceStructuredCase waitForFlag: answered.
					TransferResult build: [ Array with: each ] ] ]
		answering: (AnswerPlan on: ZeroDivide choose: #use with: { 21 }) ]
			on: Exception
			do: [ :e | Checkpoint reach: #invokerAsked. e pass ].
	after := self ledgerFootprint.
	self assert: { 10. 21. 30 } equals: (roots collect: [ :each | each at: 1 ]).
	(roots at: 2) at: 1 put: #writtenByTheInvoker.
	self assert: 0 equals: (RuntimeDiagnostics checkpointTrace count: [ :each | each == #invokerAsked ]).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after).
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: after)
]

{ #category : #'tests - children' }
ConformanceAnswerPlanTest >> testAPlanIsRefusedBeforeTheFirstOfManyChildren [
	"§6.8.9, §19.12.6: the refusal is one of the operation's setup and comes before acceptance, so that none
	of eight children has begun, though each could have before the others were judged. The argument is the
	last one of the last entry. Of the operation only the elements have been read: it has not come to its
	admission. In a transaction, where the children are closed, it is the same."
	| run plan before arrivals |
	arrivals := [ #(#collectionBeforeAdmission #callbackStarted #bodyRan) asArray collect: [ :name |
		RuntimeDiagnostics checkpointTrace count: [ :each | each == name ] ] ].
	run := [ :aPlan |
		(1 to: 8) asArray parallelCollect: [ :i | Checkpoint reach: #bodyRan. i ] answering: aPlan ].
	plan := (AnswerPlan on: ZeroDivide choose: #skip with: #())
		, (AnswerPlan on: KeyNotFound choose: #use with: { 1. Array new: 1 }).
	before := self childrenOf: self ledgerFootprint.
	self assert: #BoundaryViolation equals: (ConformanceStructuredCase faultOf: [ run value: plan ]).
	self
		assert: #BoundaryViolation
		equals: (Transaction atomic: [ ConformanceStructuredCase faultOf: [ run value: plan ] ]).
	self assert: #(0 0 0) asArray equals: arrivals value.
	self assert: before equals: (self childrenOf: self ledgerFootprint).
	"The same operation under a plan that may go."
	self
		assert: (1 to: 8) asArray
		equals: (run value: (AnswerPlan on: KeyNotFound choose: #use with: { 1. 2 })).
	self assert: #(1 8 8) asArray equals: arrivals value
]

{ #category : #'tests - construction' }
ConformanceAnswerPlanTest >> testAPlanKeepsOnlyWhatIsCompleted [
	"§19.12.6: an answer plan is immutable. A kind, a name or a bound that its maker could still change is refused, by
	the public constructors too, and a completed Symbol that no table knows is as good as the literal (§1.1): in a
	child, and in a transaction."
	| made large |
	made := [ :text | | bytes |
		bytes := Symbol basicNew: text size.
		text asByteArray doWithIndex: [ :byte :index | bytes basicAt: index put: byte ].
		bytes ].
	large := (SmallInteger maxVal + 1) class basicNew: 9.
	1 to: 9 do: [ :index | large basicAt: index put: 1 ].
	self assert: (self isRefused: [
		AnswerPlan primSelecting: (made value: 'every') of: nil choose: #skip with: #() times: 1 ]).
	self assert: (self isRefused: [ AnswerPlan onEveryExceptionChoose: (made value: 'skip') with: #() ]).
	self assert: (self isRefused: [ AnswerPlan on: ZeroDivide choose: (made value: 'skip') with: #() ]).
	self assert: (self isRefused: [ AnswerPlan onEveryExceptionChoose: #skip with: #() times: large ]).
	self assert: #skipped equals: (self skip: ZeroDivide under: (AnswerPlan
		primSelecting: (made value: 'every') complete
		of: nil
		choose: (made value: 'skip') complete
		with: #()
		times: large complete)).
	self assert: #skipped equals: (Transaction
		atomic: [ ConformanceAnswerPlanTest skip: ZeroDivide ]
		answering: (AnswerPlan on: ZeroDivide choose: (made value: 'skip') complete with: #()))
]

{ #category : #tests }
ConformanceAnswerPlanTest >> testAMethodThatNamesTheMarkerGovernsWithAPlanAndItsCountsAlone [
	"§19.12.6: any method may name the primitive of a governing activation. Without a plan, or without an Array of its
	own with a number for each entry, it governs nothing: the error goes on as it does without it, and no signal
	of it reaches a limit."
	| body plan foreign |
	body := '[ [ ZeroDivide new signal: ''x''. 0 ] withRestart: #use offering: #() do: [ 1 ] ] value'.
	plan := AnswerPlan onEveryExceptionChoose: #use with: #().
	foreign := [ { 0 } asReadOnlyCopy ] future value.
	[ #('' '| counts | counts := c.') with: #('probePlan: a' 'probePlan: a counts: c') do: [ :temporaries :pattern |
		ConformancePlanFailure
			addSelector: (temporaries isEmpty ifTrue: [ #probePlan: ] ifFalse: [ #probePlan:counts: ])
			withMethod: (Compiler
				compile: pattern , ' <primitive: #planMarker> ' , temporaries , ' ^ ' , body
				in: ConformancePlanFailure
				classified: #probes) ].
	self assert: #outside equals: ([ ConformancePlanFailure new probePlan: plan ]
		on: ZeroDivide do: [ :e | e return: #outside ]).
	{ nil. 7. Array new: 0. { nil }. { 'a' }. { SmallInteger maxVal }. #(0). { 0 } asReadOnlyCopy. foreign. OrderedCollection with: 0 }
		doWithIndex: [ :counts :index |
			self assert: index -> #outside equals: index -> ([ ConformancePlanFailure new probePlan: plan counts: counts ]
				on: ZeroDivide do: [ :e | e return: #outside ]) ].
	self assert: #outside equals: ([ ConformancePlanFailure new probePlan: 7 counts: { 0 } ]
		on: ZeroDivide do: [ :e | e return: #outside ]).
	self assert: 1 equals: (ConformancePlanFailure new probePlan: plan counts: { 0 }) ]
		ensure: [ #(#probePlan: #probePlan:counts:) do: [ :each |
			(ConformancePlanFailure includesSelector: each) ifTrue: [ ConformancePlanFailure removeSelector: each ] ] ]
]
