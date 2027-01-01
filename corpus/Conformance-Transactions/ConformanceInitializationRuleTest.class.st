"The rows of §34.3 for initialization rules (Foundation §4.9.4, §4.9.5; ADR-021 F.1): a rule that
reads its own binding (F-34.3-475 to -478) or stores into it (F-34.3-479, -480), and what a rule of a
write-once binding may not do, whoever reads first: outside a transaction what a transaction would
refuse it too (F-34.3-481 to -483). A handler around the read, its selector and their children are not held
to that (F-34.3-911), unless a rule or a transaction around the handler holds them."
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
	"§4.9.4: 'The structured descendants that the evaluating process creates during the evaluation are part of it', but for
	those of a scope entered before (testAChildInAScopeEnteredBeforeTheReadIsNoPartOfTheEvaluation), and 'A read of the
	binding by such a descendant is a nested read.' So whoever creates them: here the block of a handler around the read, or its exception selector, asked for a signal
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

{ #category : #support }
ConformanceInitializationRuleTest class >> region [
	"#ok, or what the creation of a region signals: a rule may not do it (§4.9.5)."
	^ self refusalOf: [ OwnedRegion create ]
]

{ #category : #'tests - handlers around the read' }
ConformanceInitializationRuleTest >> testAHandlerAroundTheReadIsNotTheRules [
	<conforms: 'F-34.3-911'>
	"§34.3 'an initialization rule that signals a Warning, read outside every transaction, with a handler around the read
	that creates a region, reads the binding in a structured child, and then resumes: the region created, the child
	receiving RecursiveInitialization, and the creation of a region by the rule after the resume still signaling
	TransactionEffectError'. The child is a callback, or a member of a scope that the handler opens."
	#(#callback #member) do: [ :kind |
		| w seen |
		seen := OrderedCollection new.
		w := self once: [ | resumed |
			resumed := Warning signal.
			resumed -> ConformanceInitializationRuleTest region ].
		self assert: #resumed -> #TransactionEffectError equals: ([ w value ] on: Warning do: [ :e |
			seen add: self class region.
			seen add: (kind == #callback
				ifTrue: [ (#(1) parallelCollect: [ :i | ConformanceInitializationRuleTest refusalOf: [ w value ] ]) first ]
				ifFalse: [ TaskScope run: [ :scope |
					(scope fork: [ ConformanceInitializationRuleTest refusalOf: [ w value ] ]) value ] ]).
			e resume: #resumed ]).
		self assert: #(#ok #RecursiveInitialization) asArray equals: seen asArray ]
]

{ #category : #support }
ConformanceInitializationRuleTest class >> read: aWriteOnce as: aString [
	"The process takes the name aString, reads, and lets a rule that it evaluates go on."
	Processor activeProcess name: aString.
	^ [ aWriteOnce value ] on: Warning do: [ :e | e resume: nil ]
]

{ #category : #support }
ConformanceInitializationRuleTest class >> read: aWriteOnce inAScopeEnteredBefore: aBlock [
	"The process 'reader911' reads aWriteOnce in the body of a scope. Its handler forks aBlock in that scope, waits for
	what it answers, and resumes. Answers { that. whether the binding was bound then. what the read answers }."
	Processor activeProcess name: 'reader911'.
	^ TaskScope run: [ :scope |
		| var childs var bound answer |
		answer := [ aWriteOnce value ] on: Warning do: [ :e |
			childs := (scope fork: aBlock) value.
			bound := aWriteOnce isBound.
			e resume: nil ].
		{ childs. bound. answer } asReadOnlyCopy ]
]

{ #category : #'tests - handlers around the read' }
ConformanceInitializationRuleTest >> testAChildInAScopeEnteredBeforeTheReadIsNoPartOfTheEvaluation [
	<conforms: 'F-34.3-911'>
	"§34.3 'with a rule that signals the Warning but creates no region, where the handler forks the child into a task scope
	that was entered before the read, and resumes only after the child's read has completed: the child evaluating the rule
	itself and its result becoming the binding, and the outer read discarding its own result and answering the child's'.
	The rule answers the name of the process that evaluates it. In the second round a callback of the child reads (§4.9.4
	'and the descendants of such a child')."
	#(#child #descendant) do: [ :reader |
		| w answer |
		w := self once: [ | name |
			name := Processor activeProcess name.
			Checkpoint reach: ('evaluated911' , reader) asSymbol.
			Warning signal.
			name ].
		answer := [ ConformanceInitializationRuleTest
			read: w
			inAScopeEnteredBefore: (reader == #child
				ifTrue: [ [ ConformanceInitializationRuleTest read: w as: 'child911' ] ]
				ifFalse: [ [ (#(1) parallelCollect: [ :i |
					ConformanceInitializationRuleTest read: w as: 'child911' ]) first ] ]) ] future value.
		self assert: #('child911' true 'child911') asArray equals: answer asArray.
		self assert: 2 equals: (self arrivalsAt: ('evaluated911' , reader) asSymbol).
		self assert: 'child911' equals: w value ]
]

{ #category : #'tests - handlers around the read' }
ConformanceInitializationRuleTest >> testAHandlerWithinAnEnclosingRuleOrTransactionIsHeldToIt [
	"§4.9.5 'The restriction of an enclosing evaluation within which the handler was established still covers them, and so do
	the rules of a transaction in which they run': the handler around the read of the inner binding is not the inner rule's,
	but the outer rule or the transaction evaluates it. Neither it nor a child of it may create a region, and the child is
	part of both evaluations."
	#(#rule #transaction) do: [ :around |
		| cells inner outer log |
		cells := SharedStorage size: 1 initial: nil.
		log := SharedStorage size: 1 initial: nil.
		inner := self once: [ Warning signal. ConformanceInitializationRuleTest region ].
		outer := self once: [
			[ inner value ] on: Warning do: [ :e |
				log at: 1 put: (ConformanceInitializationRuleTest whatIsRefusedReading: { inner. cells at: 1 }).
				e resume: nil ] ].
		cells at: 1 put: (around == #rule ifTrue: [ outer ] ifFalse: [ inner ]).
		self assert: #TransactionEffectError equals: (around == #rule
			ifTrue: [ outer value ]
			ifFalse: [ Transaction atomic: [
				[ inner value ] on: Warning do: [ :e |
					log at: 1 put: (ConformanceInitializationRuleTest whatIsRefusedReading: { inner. inner }).
					e resume: nil ] ] ]).
		self
			assert: #(#TransactionEffectError #TransactionEffectError #RecursiveInitialization #RecursiveInitialization) asArray
			equals: (log at: 1) asArray ]
]

{ #category : #support }
ConformanceInitializationRuleTest class >> whatIsRefusedReading: bindings [
	"What the creation of a region signals here and in a child, and what a child's reads of the two bindings signal."
	| first second |
	first := bindings at: 1.
	second := bindings at: 2.
	^ ({ self region } , (#(1 2 3) parallelCollect: [ :i |
		i = 1 ifTrue: [ ConformanceInitializationRuleTest region ] ifFalse: [
			ConformanceInitializationRuleTest refusalOf: [ (i = 2 ifTrue: [ first ] ifFalse: [ second ]) value ] ] ])) asReadOnlyCopy
]
