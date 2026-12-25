"The rows of §34.3 for the initialization rule of a process-local binding (Foundation §6.4; ADR-021
F.1): when a process evaluates it (F-34.3-491, -492, -501), what it may do and what a transaction makes of
it (F-34.3-493 to -496, -500), and a rule that fails, reads its own binding or stores into it
(F-34.3-497 to -499)."
Class {
	#name : #ConformanceProcessLocalTest,
	#superclass : #ConformanceBindingCase,
	#category : 'Conformance-Transactions'
}

{ #category : #'tests - evaluation' }
ConformanceProcessLocalTest >> testEachProcessEvaluatesTheRuleAtItsFirstRead [
	<conforms: 'F-34.3-491'>
	"Not when it is created, once at its first read, and not again; a structured child, an
	independent one and the creator each for a binding of their own."
	| local child |
	local := self local: [ Checkpoint reach: #ruled491. Dictionary new ].
	self deny: local isBound.
	child := [ | before first |
		before := local isBound.
		first := local value.
		{ before. local isBound. first == local value } asReadOnlyCopy ] asSafeCallable.
	self assert: #(false true true) asArray equals: [ child value ] future value.
	self assert: 1 equals: (self arrivalsAt: #ruled491).
	self deny: local isBound.
	self assert: local value == local value.
	self assert: 2 equals: (self arrivalsAt: #ruled491).
	self assert: #(false true true) asArray equals: [ child value ] future value.
	self assert: { #(false true true) asArray. #(false true true) asArray }
		equals: (#(1 2) parallelCollect: [ :each | child value ]) asArray.
	self assert: 5 equals: (self arrivalsAt: #ruled491)
]

{ #category : #'tests - evaluation' }
ConformanceProcessLocalTest >> testAStoreAndANilResultInitializeTheBinding [
	<conforms: 'F-34.3-492'>
	| stored computed |
	stored := self local: [ Checkpoint reach: #ruled492. #ruled ].
	stored value: nil.
	self assert: stored value isNil.
	stored value: 3.
	self assert: 3 equals: stored value.
	self assert: 0 equals: (self arrivalsAt: #ruled492).
	computed := self local: [ Checkpoint reach: #nil492. nil ].
	self assert: computed value isNil.
	self assert: computed value isNil.
	self assert: computed isBound.
	self assert: 1 equals: (self arrivalsAt: #nil492)
]

{ #category : #'tests - evaluation' }
ConformanceProcessLocalTest >> testEachTurnOfAnActorEvaluatesTheRule [
	<conforms: 'F-34.3-501'>
	"A turn has a fresh logical process, and the value ends with it."
	| local reference |
	local := self local: [ Checkpoint reach: #ruled501. Dictionary new ].
	reference := (Actor spawn: ConformanceRuleActor with: (ActorSpec named: 'turns501')) reference.
	reference send: #readTwice: with: local; send: #readTwice: with: local.
	self waitForArrivals: 2 at: #sameTwice501.
	self assert: 2 equals: (self arrivalsAt: #ruled501)
]

{ #category : #'tests - effects' }
ConformanceProcessLocalTest >> testAnExternalEffectIsPerformedOutsideATransactionAndRefusedInsideOne [
	<conforms: 'F-34.3-493'>
	"Read first inside a transaction, the rule receives TransactionEffectError at the operation, and
	the binding stays uninitialized; the read after the transaction evaluates the rule again and
	performs the effect."
	| local |
	local := self local: [ | region |
		Checkpoint reach: #begun493.
		region := OwnedRegion create.
		Checkpoint reach: #created493.
		region ].
	self assert: #TransactionEffectError equals: (ConformanceTransactionCase faultOf: [ Transaction atomic: [ local value ] ]).
	self assert: #TransactionEffectError equals: (Transaction atomic: [ ConformanceTransactionCase faultOf: [ local value ] ]).
	self deny: local isBound.
	self assert: 2 equals: (self arrivalsAt: #begun493).
	self assert: 0 equals: (self arrivalsAt: #created493).
	self assert: (local value isKindOf: OwnedRegion).
	self assert: local value == (Transaction atomic: [ local value ]).
	self assert: 3 equals: (self arrivalsAt: #begun493).
	self assert: 1 equals: (self arrivalsAt: #created493)
]

{ #category : #'tests - effects' }
ConformanceProcessLocalTest >> testAnInitializationEndsAsItsTransactionDoes [
	<conforms: 'F-34.3-494'>
	"An abort takes the initialization and the rule's shared write with it, a commit publishes both."
	| cell local |
	cell := SharedStorage size: 1 initial: 0.
	local := self local: [ Checkpoint reach: #ruled494. cell at: 1 put: (cell at: 1) + 1. #ruled ].
	[ Transaction atomic: [ local value. Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self deny: local isBound.
	self assert: 0 equals: (cell at: 1).
	self assert: #ruled equals: (Transaction atomic: [ local value ]).
	self assert: local isBound.
	self assert: 1 equals: (cell at: 1).
	self assert: #ruled equals: local value.
	self assert: 2 equals: (self arrivalsAt: #ruled494)
]

{ #category : #'tests - effects' }
ConformanceProcessLocalTest >> testAnExecutionThatRunsAgainEvaluatesTheRuleAgain [
	<conforms: 'F-34.3-495'>
	"The first execution initializes the binding, and another process then writes a cell it read:
	the execution is discarded with the initialization and the rule's write, and the next one
	evaluates the rule again."
	| conflict cell local var outcome |
	conflict := SharedStorage size: 1 initial: 0.
	cell := SharedStorage size: 1 initial: 0.
	local := self local: [ Checkpoint reach: #ruled495. cell at: 1 put: (cell at: 1) + 1. conflict at: 1 ].
	self exchange: #(initialized495 written495) named: #discardedInitialization during: [ | reader |
		reader := [ Transaction atomic: [ | bound value |
			bound := local isBound.
			value := local value.
			Checkpoint reach: #initialized495.
			Checkpoint await: #written495.
			{ bound. value } asReadOnlyCopy ] ] future.
		Checkpoint await: #initialized495.
		conflict at: 1 put: #written.
		Checkpoint reach: #written495.
		outcome := reader value ].
	self assert: #(false #written) asArray equals: outcome.
	self assert: 1 equals: (cell at: 1).
	self assert: 2 equals: (self arrivalsAt: #ruled495)
]

{ #category : #'tests - effects' }
ConformanceProcessLocalTest >> testAClosedChildsDiscardedInitializationIsUndoneForTheParent [
	<conforms: 'F-34.3-496'>
	| local answer |
	local := self local: [ Checkpoint reach: #ruled496. #ruled ].
	answer := Transaction atomic: [ | inside after |
		inside := [ Transaction atomicNested: [ local value. Error signal: local isBound printString ] ]
			on: Error
			do: [ :e | e return: e messageText ].
		after := local isBound.
		{ inside. after. local value } asReadOnlyCopy ].
	self assert: { 'true'. false. #ruled } equals: answer.
	self assert: 2 equals: (self arrivalsAt: #ruled496)
]

{ #category : #'tests - effects' }
ConformanceProcessLocalTest >> testAReadInsideAWriteOnceRuleIsHeldToItsRestriction [
	<conforms: 'F-34.3-500'>
	"Its own process reads the binding first in the rule of a write-once binding, outside a
	transaction: the effect is refused there, nothing is stored, and the read outside that rule
	performs it."
	| local w |
	local := self local: [ OwnedRegion create. #created ].
	w := self once: [ local value ].
	self assert: #TransactionEffectError equals: (ConformanceTransactionCase faultOf: [ w value ]).
	self deny: w isBound.
	self deny: local isBound.
	self assert: #created equals: local value.
	self assert: #created equals: w value
]

{ #category : #'tests - failures' }
ConformanceProcessLocalTest >> testARuleLeftByAnExceptionStoresNothing [
	<conforms: 'F-34.3-497'>
	"The handler that encloses the read receives the exception; the next read evaluates the rule
	again. A handler that resumes lets the rule go on."
	| cell local |
	cell := SharedStorage size: 1 initial: 0.
	local := self local: [
		cell at: 1 put: (cell at: 1) + 1.
		Warning signal: (cell at: 1) printString ].
	self assert: '1' equals: ([ local value ] on: Warning do: [ :e | e return: e messageText ]).
	self deny: local isBound.
	self assert: '2' equals: ([ local value ] on: Warning do: [ :e | e return: e messageText ]).
	self assert: #resumed equals: ([ local value ] on: Warning do: [ :e | e resume: #resumed ]).
	self assert: #resumed equals: local value.
	self assert: 3 equals: (cell at: 1)
]

{ #category : #'tests - failures' }
ConformanceProcessLocalTest >> testARuleThatReadsItsOwnBindingReceivesRecursiveInitialization [
	<conforms: 'F-34.3-498'>
	"At the nested read, with no second evaluation: not handled, the rule fails and nothing is
	stored; handled, its result initializes the binding. Of two rules that read each other's binding
	the second receives it, where the cycle closes. A process the rule creates has a binding of its
	own and evaluates the rule for itself."
	| holder local handled first second child |
	holder := self newFlag.
	local := self local: [ Checkpoint reach: #ruled498. (holder at: 1) value ].
	holder at: 1 put: local.
	self assert: #RecursiveInitialization equals: (ConformanceTransactionCase faultOf: [ local value ]).
	self assert: 1 equals: (self arrivalsAt: #ruled498).
	self deny: local isBound.
	self assert: #RecursiveInitialization equals: (ConformanceTransactionCase faultOf: [ Transaction atomic: [ local value ] ]).
	self deny: local isBound.
	handled := self local: [ [ (holder at: 1) value ] on: RecursiveInitialization do: [ :e | e return: #handled ] ].
	holder at: 1 put: handled.
	self assert: #handled equals: handled value.
	self assert: handled isBound.
	first := self local: [ (holder at: 1) value , ' first' ].
	second := self local: [ [ first value ] on: RecursiveInitialization do: [ :e | e return: 'closed' ] ].
	holder at: 1 put: second.
	self assert: 'closed first' equals: first value.
	self assert: 'closed' equals: second value.
	child := self local: [
		Processor activeProcess name = 'child498'
			ifTrue: [ #child ]
			ifFalse: [ [ Processor activeProcess name: 'child498'. (holder at: 1) value ] future value ] ].
	holder at: 1 put: child.
	self assert: #child equals: child value
]

{ #category : #'tests - failures' }
ConformanceProcessLocalTest >> testARuleThatStoresIntoItsOwnBindingAnswersTheStoredValue [
	<conforms: 'F-34.3-499'>
	| holder local |
	holder := self newFlag.
	local := self local: [ (holder at: 1) value: 10. (holder at: 1) value = 10 ifTrue: [ 20 ] ifFalse: [ 30 ] ].
	holder at: 1 put: local.
	self assert: 10 equals: local value.
	self assert: 10 equals: local value
]
