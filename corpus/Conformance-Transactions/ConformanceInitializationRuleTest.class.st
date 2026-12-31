"The rows of §34.3 for initialization rules (Foundation §4.9.4, §4.9.5; ADR-021 F.1): a rule that
reads its own binding (F-34.3-475 to -478) or stores into it (F-34.3-479, -480), and what a rule of a
write-once binding may not do, whoever reads first: outside a transaction what a transaction would
refuse it too (F-34.3-481 to -483), and an exception selector around the read is not held to that."
Class {
	#name : #ConformanceInitializationRuleTest,
	#superclass : #ConformanceBindingCase,
	#category : 'Conformance-Transactions'
}

{ #category : #support }
ConformanceInitializationRuleTest class >> refusalOf: aBlock [
	"What aBlock signals, as faultOf: answers it, for a block that a rule or its child evaluates."
	^ ConformanceTransactionCase faultOf: aBlock
]

{ #category : #support }
ConformanceInitializationRuleTest >> refusedOperations [
	"The operations of F-34.3-481 as blocks that a rule may capture: external input, an actor send, a
	region's creation and an independent child. The actor notes its message (sent481). The input is the
	clock and not the system's entropy, with which no two runs of a seed allocate the same (the release
	gate compares them, gc_checks.py determinism)."
	| reference |
	reference := (Actor spawn: ConformanceRuleActor with: (ActorSpec named: 'rule481')) reference.
	^ { [ SystemClock monotonicMillis ]. [ reference send: #rule: with: #sent481 ]. [ OwnedRegion create ].
		[ [ 3 ] future ] }
		collect: [ :each | each asSafeCallable ]
]

{ #category : #'tests - recursion' }
ConformanceInitializationRuleTest >> testARuleThatReadsItsOwnUnboundBindingReceivesRecursiveInitialization [
	<conforms: 'F-34.3-475'>
	"The nested read signals, evaluates nothing a second time, and the rule, which does not handle
	it, fails: the outer read receives the failure and the binding stays unbound. A later read
	evaluates the rule again."
	| holder w |
	holder := self newFlag.
	w := self once: [ | nested |
		Checkpoint reach: #begun475.
		nested := (holder at: 1) value.
		Checkpoint reach: #past475.
		nested ].
	holder at: 1 put: w.
	self assert: #RecursiveInitialization equals: (ConformanceTransactionCase faultOf: [ w value ]).
	self assert: 1 equals: (self arrivalsAt: #begun475).
	self deny: w isBound.
	self assert: #RecursiveInitialization equals: (ConformanceTransactionCase faultOf: [ Transaction atomic: [ w value ] ]).
	self assert: 2 equals: (self arrivalsAt: #begun475).
	self assert: 0 equals: (self arrivalsAt: #past475).
	self deny: w isBound.
	self assert: (RecursiveInitialization inheritsFrom: UnboundBinding)
]

{ #category : #'tests - recursion' }
ConformanceInitializationRuleTest >> testARuleThatHandlesRecursiveInitializationBindsItsResult [
	<conforms: 'F-34.3-476'>
	| answers |
	answers := (1 to: 2) collect: [ :i | | holder w |
		holder := self newFlag.
		w := self once: [ [ (holder at: 1) value ] on: RecursiveInitialization do: [ :e | e return: #handled ] ].
		holder at: 1 put: w.
		i = 1 ifTrue: [ { w value. w value } ] ifFalse: [ { (Transaction atomic: [ w value ]). w value } ] ].
	answers do: [ :each | self assert: #(#handled #handled) asArray equals: each ]
]

{ #category : #'tests - recursion' }
ConformanceInitializationRuleTest >> testTwoRulesThatReadEachOthersBindingsReceiveItWhereTheCycleCloses [
	<conforms: 'F-34.3-477'>
	"first's rule reads second, whose rule reads first: there the cycle closes and the signal is
	received, in second's rule. Handled there, both bindings are bound; not handled, neither is."
	#(true false) do: [ :handles |
		| holder first second answer |
		holder := SharedStorage size: 2 initial: 0.
		first := self once: [ Checkpoint reach: #first477. (holder at: 2) value , ' first' ].
		second := self once: [
			Checkpoint reach: #second477.
			handles
				ifTrue: [ [ (holder at: 1) value ] on: RecursiveInitialization do: [ :e | e return: 'closed' ] ]
				ifFalse: [ (holder at: 1) value ] ].
		holder at: 1 put: first; at: 2 put: second.
		answer := [ first value ] on: RecursiveInitialization do: [ :e | e return: #received ].
		handles
			ifTrue: [
				self assert: 'closed first' equals: answer.
				self assert: 'closed' equals: second value ]
			ifFalse: [ self assert: #received equals: answer ].
		self assert: handles equals: first isBound.
		self assert: handles equals: second isBound ].
	self assert: 2 equals: (self arrivalsAt: #first477).
	self assert: 2 equals: (self arrivalsAt: #second477)
]

{ #category : #'tests - recursion' }
ConformanceInitializationRuleTest >> testAStructuredChildOfTheRuleIsPartOfItsEvaluation [
	<conforms: 'F-34.3-478'>
	"A callback of a parallel collection the rule runs reads the rule's binding and receives
	RecursiveInitialization, as the rule itself would, outside a transaction and inside one."
	| inside |
	inside := [ :atomic | | holder w |
		holder := self newFlag.
		w := self once: [
			(#(1 2) parallelCollect: [ :each |
				ConformanceInitializationRuleTest refusalOf: [ (holder at: 1) value ] ]) asArray asReadOnlyCopy ].
		holder at: 1 put: w.
		atomic ifTrue: [ Transaction atomic: [ w value ] ] ifFalse: [ w value ] ].
	#(false true) do: [ :atomic |
		self
			assert: #(#RecursiveInitialization #RecursiveInitialization) asArray
			equals: (inside value: atomic) ]
]

{ #category : #'tests - recursion' }
ConformanceInitializationRuleTest >> testAChildOfAHandlerAroundTheReadIsPartOfTheEvaluation [
	<conforms: 'F-34.3-478'>
	"§4.9.4: 'The structured descendants that the evaluating process creates during the evaluation are part of it,
	because they settle before the rule completes. A read of the binding by such a descendant is a nested read.' So
	whoever creates them: here the block of a handler around the read, or its exception selector, asked for a signal
	of the rule or by isNested in a handler of the rule. In 0.11.0 the children of the first two evaluated the
	rule themselves."
	| run |
	run := [ :way :w | | var answers read answer |
		answers := nil.
		read := [ answers := (#(1 2) parallelCollect: [ :each |
			(#(1) parallelCollect: [ :inner | ConformanceInitializationRuleTest refusalOf: [ w value ] ]) first ]) asArray ].
		answer := [ w value ]
			on: (way == #block
				ifTrue: [ Warning ]
				ifFalse: [ ConformanceSelectingBlock selecting: [ :e | e class == Warning and: [ read value. true ] ] ])
			do: [ :e |
				way == #block ifTrue: [ read value ].
				e return: 'own' ].
		{ answers. answer } ].
	#(#block #selector #isNested) do: [ :way |
		#(false true) do: [ :atomic | | w result |
			w := way == #isNested
				ifTrue: [ self once: [ [ Warning signal ] on: Warning do: [ :e | e return: e isNested printString ] ] ]
				ifFalse: [ self once: [ Warning signal. 'went' ] ].
			result := atomic
				ifTrue: [ Transaction atomic: [ (run value: way value: w) printString ] ]
				ifFalse: [ (run value: way value: w) printString ].
			self
				assert: { #(#RecursiveInitialization #RecursiveInitialization) asArray. way == #isNested ifTrue: [ 'true' ] ifFalse: [ 'own' ] } printString
				equals: result.
			self assert: way == #isNested equals: w isBound ] ]
]

{ #category : #'tests - recursion' }
ConformanceInitializationRuleTest >> testAnotherProcessEvaluatesTheRuleItself [
	<conforms: 'F-34.3-478'>
	"A second process reads the binding while the first evaluates the rule: it is no part of that
	evaluation, evaluates the rule itself and publishes first; the first then answers its value."
	| w var second var first |
	w := self once: [ | name |
		name := Processor activeProcess name.
		name = 'first478' ifTrue: [ Checkpoint reach: #firstInside478. Checkpoint await: #secondDone478 ].
		name ].
	self exchange: #(firstInside478 secondDone478) named: #twoEvaluations during: [ | reader |
		reader := [ Processor activeProcess name: 'first478'. w value ] future.
		Checkpoint await: #firstInside478.
		second := [ Processor activeProcess name: 'second478'. w value ] future value.
		Checkpoint reach: #secondDone478.
		first := reader value ].
	self assert: 'second478' equals: second.
	self assert: 'second478' equals: first
]

{ #category : #'tests - stores' }
ConformanceInitializationRuleTest >> testARuleThatStoresIntoItsOwnBindingAnswersTheStoredValue [
	<conforms: 'F-34.3-479'>
	"The rule stores 10 and answers 20: the store was the first, so the nested read after it and the
	outer read answer 10, and the rule's result is discarded without a signal. Inside a transaction
	the binding is bound for the transaction alone until it publishes."
	| holder outside w var inside var seen |
	holder := SharedStorage size: 2 initial: 0.
	outside := self once: [ (holder at: 1) value: 10. holder at: 2 put: (holder at: 1) value. 20 ].
	holder at: 1 put: outside.
	self assert: 10 equals: outside value.
	self assert: 10 equals: (holder at: 2).
	self assert: 10 equals: outside value.
	w := self once: [ (holder at: 1) value: 10. holder at: 2 put: (holder at: 1) value + 1. 20 ].
	holder at: 1 put: w.
	self exchange: #(read479 observed479) named: #ownStoreInside during: [ | reader |
		reader := [ Transaction atomic: [ | value |
			value := w value.
			Checkpoint reach: #read479.
			Checkpoint await: #observed479.
			{ value. w isBound } asReadOnlyCopy ] ] future.
		Checkpoint await: #read479.
		seen := w isBound.
		Checkpoint reach: #observed479.
		inside := reader value ].
	self deny: seen.
	self assert: #(10 true) asArray equals: inside.
	self assert: 11 equals: (holder at: 2).
	self assert: 10 equals: w value
]

{ #category : #'tests - stores' }
ConformanceInitializationRuleTest >> testAnOwnStoreDiscardedWithAClosedChildLeavesTheRulesResult [
	<conforms: 'F-34.3-480'>
	"Inside a transaction the rule's store of its binding is a closed child's whose failure the rule
	handles: the binding is unbound when the rule completes, and its result is the first store."
	| holder w |
	holder := self newFlag.
	w := self once: [
		[ Transaction atomicNested: [ (holder at: 1) value: #child. Error signal: 'discarded' ] ]
			on: Error do: [ :e | e return: nil ].
		(holder at: 1) isBound ifTrue: [ #stillBound ] ifFalse: [ #result ] ].
	holder at: 1 put: w.
	self assert: #(#result true) asArray equals: (Transaction atomic: [ { w value. w isBound } asReadOnlyCopy ]).
	self assert: #result equals: w value
]

{ #category : #'tests - effects' }
ConformanceInitializationRuleTest >> testARuleWithAnExternalEffectIsRefusedWhoeverReadsFirst [
	<conforms: 'F-34.3-481'>
	"External input, an actor send, a region's creation and an independent child signal
	TransactionEffectError at the operation, outside a transaction as inside one: the read receives
	the failure, nothing is stored or sent, and the next read evaluates the rule again. Outside a rule
	each is accepted, right after the refusal too."
	self refusedOperations do: [ :operation |
		| w before |
		before := self arrivalsAt: #begun481.
		w := self once: [ Checkpoint reach: #begun481. operation value. Checkpoint reach: #past481. #done ].
		self assert: #TransactionEffectError equals: (ConformanceTransactionCase faultOf: [ w value ]).
		self deny: w isBound.
		self assert: #TransactionEffectError equals: (ConformanceTransactionCase faultOf: [ Transaction atomic: [ w value ] ]).
		self deny: w isBound.
		self assert: #TransactionEffectError equals: (ConformanceTransactionCase faultOf: [ w value ]).
		self assert: before + 3 equals: (self arrivalsAt: #begun481) ].
	self assert: 0 equals: (self arrivalsAt: #past481).
	self assert: 0 equals: (self arrivalsAt: #sent481).
	self refusedOperations do: [ :operation |
		self assert: #ok equals: (ConformanceTransactionCase faultOf: [ operation value ]) ].
	self waitForArrivals: 1 at: #sent481
]

{ #category : #'tests - effects' }
ConformanceInitializationRuleTest >> testARulesStructuredChildIsRefusedTheSameAndAHandledRefusalLetsTheResultStore [
	<conforms: 'F-34.3-482'>
	"The rule handles each refusal, its own and those its callbacks received, and completes: its
	result is stored."
	| operations refused w |
	operations := self refusedOperations asReadOnlyCopy.
	refused := { #TransactionEffectError. #TransactionEffectError. #TransactionEffectError. #TransactionEffectError }.
	{ [ :rule | rule value ]. [ :rule | Transaction atomic: [ rule value ] ] } do: [ :read |
		| own children |
		own := self once: [
			(operations collect: [ :each | ConformanceInitializationRuleTest refusalOf: [ each value ] ]) asArray asReadOnlyCopy ].
		self assert: refused equals: (read value: own).
		self assert: own isBound.
		children := self once: [
			(operations parallelCollect: [ :each | ConformanceInitializationRuleTest refusalOf: [ each value ] ]) asArray asReadOnlyCopy ].
		self assert: refused equals: (read value: children).
		self assert: children isBound ].
	w := self once: [ #(1 2) parallelCollect: [ :each | OwnedRegion create. each ]. #done ].
	self should: [ w value ] raise: Error.
	self deny: w isBound
]

{ #category : #'tests - effects' }
ConformanceInitializationRuleTest >> testATaskScopeAndATransferCollectionAreRefusedInARule [
	<conforms: 'F-34.3-483'>
	{ [ TaskScope run: [ :scope | 3 ] ]. [ #(1 2) parallelCollectTransfer: [ :each | TransferResult build: [ Array with: each ] ] ] } do: [ :operation |
		| callable w |
		callable := operation asSafeCallable.
		w := self once: [ callable value. #done ].
		self assert: #TransactionEffectError equals: (ConformanceTransactionCase faultOf: [ w value ]).
		self assert: #TransactionEffectError equals: (ConformanceTransactionCase faultOf: [ Transaction atomic: [ w value ] ]).
		self deny: w isBound.
		self assert: #ok equals: (ConformanceTransactionCase faultOf: [ operation value ]) ]
]

{ #category : #'tests - effects' }
ConformanceInitializationRuleTest >> testAnExceptionSelectorAroundTheReadIsNotTheRules [
	"§4.9.5: what decides for a handler around the read belongs to its on:do: and not to the rule, whether a signal
	of the rule asks it or isNested in a handler of the rule."
	| log selector |
	log := OrderedCollection new.
	selector := ConformanceSelectingBlock selecting: [ :e |
		e class == Warning and: [ log add: Transaction restrictsEffects. true ] ].
	self assert: 'true' equals: ([ (WriteOnce rule: [
		[ Warning signal ] on: Warning do: [ :e |
			e return: (e isNested and: [ Transaction restrictsEffects ]) printString ] ]) value ]
				on: selector
				do: [ :e | e return: #own ]).
	self assert: #own equals: ([ (WriteOnce rule: [ Warning signal ]) value ] on: selector do: [ :e | e return: #own ]).
	self assert: { false. false } equals: log asArray
]
