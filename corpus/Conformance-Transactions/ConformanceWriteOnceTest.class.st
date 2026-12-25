"The rows of §34.3 for write-once bindings (Foundation §4.9.3, §4.9.4; ADR-019 K.1; ADR-021 F.1): the
first store and its publication with a transaction (F-34.3-462 to -466), its discard with a closed
child or an attempt (F-34.3-464, -467, -468), a rule whose evaluation lost the binding to another
store, outside a transaction and inside one (F-34.3-469 to -471, -487 to -489), a binding without a
rule (F-34.3-472, -486, -490), nil as a value (F-34.3-473) and the bound test (F-34.3-474). What a rule
may read and do is ConformanceInitializationRuleTest's."
Class {
	#name : #ConformanceWriteOnceTest,
	#superclass : #ConformanceBindingCase,
	#category : 'Conformance-Transactions'
}

{ #category : #tasks }
ConformanceWriteOnceTest class >> bind: aWriteOnce andSet: aCell [
	"F-34.3-463's writer: one transaction makes the first store and writes the cell."
	Transaction atomic: [ aWriteOnce value: #bound. aCell at: 1 put: 1 ].
	^ #wrote
]

{ #category : #tasks }
ConformanceWriteOnceTest class >> readPairsOf: bindings and: cells [
	"F-34.3-463's reader: how many bindings it found bound while the cell written with them still
	read 0. It reads each pair until the binding is bound."
	| var wrong |
	wrong := 0.
	bindings with: cells do: [ :each :cell |
		[ each isBound ] whileFalse: [ Processor yield ].
		(cell at: 1) = 0 ifTrue: [ wrong := wrong + 1 ] ].
	^ wrong
]

{ #category : #'tests - publication' }
ConformanceWriteOnceTest >> testATransactionNeverCombinesAnEarlierDatumWithTheBindingOfALaterPublication [
	<conforms: 'F-34.3-462'>
	"A transaction has read a shared cell; another publishes the binding's first store and a new
	value of the cell in one event. The first transaction then reads the binding: it is recovered,
	and only an execution that read the new datum gets past that read."
	| cell w var answer |
	cell := SharedStorage size: 1 initial: #before.
	w := self once: nil.
	self exchange: #(datumRead462 published462 combined462) named: #laterPublication during: [ | reader |
		reader := [ Transaction atomic: [ | datum bound |
			datum := cell at: 1.
			Checkpoint reach: #datumRead462.
			Checkpoint await: #published462.
			bound := w value.
			Checkpoint reach: #combined462.
			datum == #before ifTrue: [ Checkpoint reach: #torn462 ].
			{ datum. bound } asReadOnlyCopy ] ] future.
		Checkpoint await: #datumRead462.
		Transaction atomic: [ w value: #bound. cell at: 1 put: #after ].
		Checkpoint reach: #published462.
		answer := reader value ].
	self assert: #(#after #bound) asArray equals: answer.
	self assert: 2 equals: (self arrivalsAt: #datumRead462).
	self assert: 0 equals: (self arrivalsAt: #torn462)
]

{ #category : #'tests - publication' }
ConformanceWriteOnceTest >> testAnOrdinaryReaderNeverSeesTheBindingAheadOfTheTransactionsOtherWrites [
	<conforms: 'F-34.3-463'>
	"Two readers follow a writer over a row of bindings, each bound in one transaction with a cell:
	a reader that finds a binding bound finds its cell written. The interleaving inside a
	publication has no checkpoint; the seeds and the parallel executor vary it."
	| bindings cells readers writer |
	bindings := ((1 to: 12) collect: [ :i | self once: nil ]) asArray asReadOnlyCopy.
	cells := ((1 to: 12) collect: [ :i | SharedStorage size: 1 initial: 0 ]) asArray asReadOnlyCopy.
	readers := (1 to: 2) collect: [ :i | [ ConformanceWriteOnceTest readPairsOf: bindings and: cells ] future ].
	writer := [ bindings with: cells do: [ :each :cell | ConformanceWriteOnceTest bind: each andSet: cell ]. #wrote ] future.
	readers do: [ :each | self assert: 0 equals: each value ].
	self assert: #wrote equals: writer value
]

{ #category : #'tests - publication' }
ConformanceWriteOnceTest >> testATentativeFirstStoreIsTheTransactionsUntilItPublishes [
	<conforms: 'F-34.3-464'>
	<conforms: 'F-34.3-465'>
	<conforms: 'F-34.3-466'>
	"Discarded with its attempt, the tentative store leaves the binding unbound. Before the
	publication the transaction reads its own store without the rule, its bound test answers true
	and a second store fails with the binding unchanged, while another process finds the binding
	unbound; the publication binds it for everyone."
	| w var inside var outside |
	w := self once: [ Checkpoint reach: #ruled465. #ruled ].
	[ Transaction atomic: [ w value: #discarded. Error signal: 'abort' ] ] on: Error do: [ :e | e return: nil ].
	self deny: w isBound.
	self deny: [ w isBound ] future value.
	self exchange: #(stored466 observed466) named: #tentativeStore during: [ | storer |
		storer := [ Transaction atomic: [ | before refused |
			before := w isBound.
			w value: #tentative.
			refused := ConformanceTransactionCase faultOf: [ w value: #second ].
			Checkpoint reach: #stored466.
			Checkpoint await: #observed466.
			{ before. w isBound. refused. w value } asReadOnlyCopy ] ] future.
		Checkpoint await: #stored466.
		outside := w isBound.
		Checkpoint reach: #observed466.
		inside := storer value ].
	self deny: outside.
	self assert: #(false true #ImmutableError #tentative) asArray equals: inside.
	self assert: 0 equals: (self arrivalsAt: #ruled465).
	self assert: #tentative equals: w value.
	self assert: #tentative equals: [ w value ] future value.
	self assert: #ImmutableError equals: (ConformanceTransactionCase faultOf: [ Transaction atomic: [ w value: #again ] ])
]

{ #category : #'tests - publication' }
ConformanceWriteOnceTest >> testAClosedChildsDiscardedFirstStoreLeavesTheBindingUnboundForTheParent [
	<conforms: 'F-34.3-467'>
	"The bound test answers true inside the child that stored and false in the parent that handled
	the child's failure; the parent may then make the first store."
	| w answer |
	w := self once: nil.
	answer := Transaction atomic: [ | inside after |
		inside := [ Transaction atomicNested: [
				w value: #child.
				Error signal: w isBound printString ] ]
			on: Error
			do: [ :e | e return: e messageText ].
		after := w isBound.
		w value: #parent.
		{ inside. after. w isBound. w value } ].
	self assert: { 'true'. false. true. #parent } equals: answer.
	self assert: #parent equals: w value
]

{ #category : #'tests - publication' }
ConformanceWriteOnceTest >> testATransactionWhoseTentativeStoreLostFailsBeforeEffectWhenItExecutesAgain [
	<conforms: 'F-34.3-468'>
	"An ordinary first store is accepted while a transaction holds a tentative one: the transaction
	does not publish, and its re-executed store finds the binding bound and fails with
	ImmutableError; the write it made beside the store is not published either."
	| w cell var outcome |
	w := self once: nil.
	cell := SharedStorage size: 1 initial: 0.
	self exchange: #(stored468 accepted468) named: #ordinaryStoreWins during: [ | loser |
		loser := [ ConformanceTransactionCase faultOf: [ Transaction atomic: [
			Checkpoint reach: #executes468.
			cell at: 1 put: 1.
			w value: #tentative.
			Checkpoint reach: #stored468.
			Checkpoint await: #accepted468 ] ] ] future.
		Checkpoint await: #stored468.
		w value: #ordinary.
		Checkpoint reach: #accepted468.
		outcome := loser value ].
	self assert: #ImmutableError equals: outcome.
	self assert: #ordinary equals: w value.
	self assert: 0 equals: (cell at: 1).
	self assert: 2 equals: (self arrivalsAt: #executes468).
	self assert: 1 equals: (self arrivalsAt: #stored468)
]

{ #category : #'tests - races' }
ConformanceWriteOnceTest >> testARuleThatFailsAfterAnotherStoreWonFailsItsOwnReader [
	<conforms: 'F-34.3-469'>
	"Outside a transaction the reader receives its rule's failure, not the value another store gave
	the binding meanwhile; the next read answers that value and evaluates nothing."
	| w var outcome |
	w := self once: [ Checkpoint reach: #begun469. Checkpoint await: #accepted469. Error signal: 'the rule''s own' ].
	self exchange: #(begun469 accepted469) named: #ruleFailsLate during: [ | reader |
		reader := [ [ w value ] on: Error do: [ :e | e return: e messageText ] ] future.
		Checkpoint await: #begun469.
		w value: #accepted.
		Checkpoint reach: #accepted469.
		outcome := reader value ].
	self assert: 'the rule''s own' equals: outcome.
	self assert: #accepted equals: w value.
	self assert: 1 equals: (self arrivalsAt: #begun469)
]

{ #category : #'tests - races' }
ConformanceWriteOnceTest >> testARuleOutsideATransactionThatLostKeepsItsWritesAndLosesItsResult [
	<conforms: 'F-34.3-470'>
	"The rule writes a shared cell and a process-local binding and completes after another first
	store was accepted: the reader answers that store's value, and both writes remain."
	| w cell local var outcome |
	cell := SharedStorage size: 1 initial: 0.
	local := SharedRegion create allocateDuring: [ ProcessLocal default: 0 ].
	w := self once: [
		cell at: 1 put: 1.
		local value: 1.
		Checkpoint reach: #written470.
		Checkpoint await: #accepted470.
		#ruled ].
	self exchange: #(written470 accepted470) named: #ruleLosesOutside during: [ | reader |
		reader := [ { w value. local value } asReadOnlyCopy ] future.
		Checkpoint await: #written470.
		w value: #accepted.
		Checkpoint reach: #accepted470.
		outcome := reader value ].
	self assert: #(#accepted 1) asArray equals: outcome.
	self assert: 1 equals: (cell at: 1).
	self assert: #accepted equals: w value
]

{ #category : #'tests - races' }
ConformanceWriteOnceTest >> testARuleInsideATransactionThatLostLeavesNoWrite [
	<conforms: 'F-34.3-471'>
	"The same rule in a transaction: the attempt is recovered, its writes gone with it, and the
	execution that follows reads the accepted binding without evaluating the rule."
	| w cell local var outcome |
	cell := SharedStorage size: 1 initial: 0.
	local := SharedRegion create allocateDuring: [ ProcessLocal default: 0 ].
	w := self once: [
		cell at: 1 put: 1.
		local value: 1.
		Checkpoint reach: #written471.
		Checkpoint await: #accepted471.
		#ruled ].
	self exchange: #(written471 accepted471) named: #ruleLosesInside during: [ | reader |
		reader := [ | value |
			value := Transaction atomic: [ Checkpoint reach: #executes471. w value ].
			{ value. local value } asReadOnlyCopy ] future.
		Checkpoint await: #written471.
		w value: #accepted.
		Checkpoint reach: #accepted471.
		outcome := reader value ].
	self assert: #(#accepted 0) asArray equals: outcome.
	self assert: 0 equals: (cell at: 1).
	self assert: #accepted equals: w value.
	self assert: 2 equals: (self arrivalsAt: #executes471).
	self assert: 1 equals: (self arrivalsAt: #written471)
]

{ #category : #'tests - races' }
ConformanceWriteOnceTest >> testANestedReadOutsideATransactionAnswersAnotherProcesssStore [
	<conforms: 'F-34.3-487'>
	"Another process's first store is accepted while the rule runs outside a transaction: the rule's
	read of its own binding then answers it, and so does the outer read."
	| holder w var outcome |
	holder := self newFlag.
	w := self once: [
		Checkpoint reach: #begun487.
		Checkpoint await: #accepted487.
		(holder at: 1) value == #accepted ifTrue: [ Checkpoint reach: #nested487 ].
		#ruled ].
	holder at: 1 put: w.
	self exchange: #(begun487 accepted487 nested487) named: #nestedReadOutside during: [ | reader |
		reader := [ w value ] future.
		Checkpoint await: #begun487.
		w value: #accepted.
		Checkpoint reach: #accepted487.
		outcome := reader value ].
	self assert: #accepted equals: outcome.
	self assert: 1 equals: (self arrivalsAt: #begun487)
]

{ #category : #'tests - races' }
ConformanceWriteOnceTest >> testNoTransactionContinuesFromItsRuleWithAnotherProcesssStore [
	<conforms: 'F-34.3-488'>
	"Another process's first store is accepted while a transaction evaluates the rule. Whether the
	rule reads its binding again or only completes, the attempt that evaluated it never goes on with
	the accepted value: the execution that answers it read the bound binding and evaluated
	nothing."
	#(true false) do: [ :nested |
		| holder w var outcome |
		holder := self newFlag.
		w := self once: [
			Checkpoint reach: #begun488.
			Checkpoint await: #accepted488.
			(nested and: [ (holder at: 1) value == #accepted ]) ifTrue: [ Checkpoint reach: #nested488 ].
			Checkpoint reach: #completed488.
			#ruled ].
		holder at: 1 put: w.
		self exchange: #(begun488 accepted488 answered488) named: #storeDuringTheRule during: [ | reader |
			reader := [ Transaction atomic: [ | value |
				Checkpoint reach: #executes488.
				value := w value.
				Checkpoint reach: #answered488.
				value ] ] future.
			Checkpoint await: #begun488.
			w value: #accepted.
			Checkpoint reach: #accepted488.
			outcome := reader value ].
		self assert: #accepted equals: outcome.
		self assert: 2 equals: (self arrivalsAt: #executes488).
		self assert: 1 equals: (self arrivalsAt: #begun488).
		self assert: 0 equals: (self arrivalsAt: #nested488).
		self assert: 1 equals: (self arrivalsAt: #answered488) ]
]

{ #category : #'tests - races' }
ConformanceWriteOnceTest >> testANestedReadOfAnAttemptNeverCombinesTheAcceptedValueWithItsView [
	<conforms: 'F-34.3-489'>
	"The store that binds the binding also rewrites a cell the attempt has read. The nested read
	signals RecursiveInitialization or the attempt is recovered; the rule never holds the accepted
	value together with the cell's earlier one."
	| holder cell w var outcome |
	holder := self newFlag.
	cell := SharedStorage size: 1 initial: #before.
	w := self once: [ | datum |
		datum := cell at: 1.
		Checkpoint reach: #begun489.
		Checkpoint await: #accepted489.
		[ (holder at: 1) value ] on: RecursiveInitialization do: [ :e | e return: nil ].
		((holder at: 1) isBound and: [ datum == #before ]) ifTrue: [ Checkpoint reach: #torn489 ].
		#ruled ].
	holder at: 1 put: w.
	self exchange: #(begun489 accepted489) named: #storeWithADatum during: [ | reader |
		reader := [ Transaction atomic: [ { w value. cell at: 1 } asReadOnlyCopy ] ] future.
		Checkpoint await: #begun489.
		Transaction atomic: [ w value: #accepted. cell at: 1 put: #after ].
		Checkpoint reach: #accepted489.
		outcome := reader value ].
	self assert: #(#accepted #after) asArray equals: outcome.
	self assert: 0 equals: (self arrivalsAt: #torn489).
	self assert: 1 equals: (self arrivalsAt: #begun489)
]

{ #category : #'tests - reads' }
ConformanceWriteOnceTest >> testAReadWithoutARuleSignalsUnboundBindingAndStoresNothing [
	<conforms: 'F-34.3-472'>
	"Outside a transaction and inside one, as often as it is asked; a later first store is
	accepted. The signal is an Error, and no RecursiveInitialization."
	| w |
	w := self once: nil.
	2 timesRepeat: [ self assert: #UnboundBinding equals: (ConformanceTransactionCase faultOf: [ w value ]) ].
	self assert: #(#UnboundBinding false) asArray equals: (Transaction atomic: [
		{ ConformanceTransactionCase faultOf: [ w value ]. w isBound } ]).
	self assert: #UnboundBinding equals: (ConformanceTransactionCase faultOf: [ Transaction atomic: [ w value ] ]).
	self assert: #UnboundBinding equals: [ ConformanceTransactionCase faultOf: [ w value ] ] future value.
	self deny: w isBound.
	self assert: 3 equals: (w value: 3).
	self assert: 3 equals: w value.
	self assert: #UnboundBinding equals: (ConformanceTransactionCase faultOf: [ WriteOnce new value ]).
	self assert: UnboundBinding superclass == Error
]

{ #category : #'tests - reads' }
ConformanceWriteOnceTest >> testNilIsAFirstBinding [
	<conforms: 'F-34.3-473'>
	"nil stored, or answered by the rule, binds as any value does: later reads answer nil and
	evaluate no rule, the bound test answers true, and a later store fails."
	| stored computed |
	stored := self once: [ Checkpoint reach: #never473. #never ].
	self assert: (stored value: nil) isNil.
	self assert: stored isBound.
	self assert: stored value isNil.
	self assert: #ImmutableError equals: (ConformanceTransactionCase faultOf: [ stored value: 3 ]).
	self assert: stored value isNil.
	self assert: 0 equals: (self arrivalsAt: #never473).
	computed := self once: [ nil ].
	self assert: computed value isNil.
	self assert: computed isBound.
	self assert: #ImmutableError equals: (ConformanceTransactionCase faultOf: [ computed value: 3 ]).
	self deny: WriteOnce unbound isNil.
	self deny: (self once: nil) isBound
]

{ #category : #'tests - reads' }
ConformanceWriteOnceTest >> testTheBoundTestEvaluatesNoRule [
	<conforms: 'F-34.3-474'>
	"Outside a transaction, inside one and in another process."
	| w |
	w := self once: [ Checkpoint reach: #ruled474. 1 ].
	self deny: w isBound.
	self deny: (Transaction atomic: [ w isBound ]).
	self deny: [ w isBound ] future value.
	self assert: 0 equals: (self arrivalsAt: #ruled474).
	self assert: 1 equals: w value.
	self assert: w isBound.
	self assert: 1 equals: (self arrivalsAt: #ruled474)
]

{ #category : #'tests - reads' }
ConformanceWriteOnceTest >> testAnInitializationWithAnEffectIsAStoreOfOrdinaryCode [
	<conforms: 'F-34.3-486'>
	"The value needs an external effect, so the binding has no rule (§4.9.5): the program performs
	the effect and makes the first store. A transaction that reads before gets UnboundBinding, the
	same transaction afterwards the value. (The clock and not Random new: see refusedOperations of
	ConformanceInitializationRuleTest.)"
	| w read time |
	w := self once: nil.
	read := [ Transaction atomic: [ w value ] ].
	self assert: #UnboundBinding equals: (ConformanceTransactionCase faultOf: read).
	time := SystemClock monotonicMillis.
	w value: time.
	self assert: time equals: read value
]

{ #category : #'tests - reads' }
ConformanceWriteOnceTest >> testATransactionThatSawTheBindingUnboundDoesNotPublishAfterItWasBound [
	<conforms: 'F-34.3-490'>
	"What a read that signaled UnboundBinding observed is validated like any read: another
	execution binds the binding, and the transaction, which wrote what it concluded, executes again
	and reads the value."
	| w cell var outcome |
	w := self once: nil.
	cell := SharedStorage size: 1 initial: 0.
	self exchange: #(unbound490 bound490) named: #boundAfterTheSignal during: [ | reader |
		reader := [ Transaction atomic: [ | seen |
			Checkpoint reach: #executes490.
			seen := [ w value ] on: UnboundBinding do: [ :e | e return: #unbound ].
			cell at: 1 put: seen.
			seen == #unbound ifTrue: [ Checkpoint reach: #unbound490. Checkpoint await: #bound490 ].
			seen ] ] future.
		Checkpoint await: #unbound490.
		w value: #bound.
		Checkpoint reach: #bound490.
		outcome := reader value ].
	self assert: #bound equals: outcome.
	self assert: #bound equals: (cell at: 1).
	self assert: 2 equals: (self arrivalsAt: #executes490)
]
