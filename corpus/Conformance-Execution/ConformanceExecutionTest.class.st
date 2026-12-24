"Conformance tests for sequential reference semantics (spec §5.1), non-local returns (§5.4) and
the enforced immutable-binding form (§6.8.4, ADR-004, ADR-012). testMutationSurvivesException
carries the <conforms: 'F-34.3-001'> pragma; the other tests pin normative statements without a
matrix row: ensure: blocks run after the handler has decided and never twice, ifCurtailed: blocks
run only when the activation is unwound, a block's ^ into a home activation that has already
returned signals CannotReturn in the executing process and returns nowhere, a binding-block
parameter cannot be rebound by assignment (CompilationError) nor an argument by reflection
(ImmutableError), the binding-block form is an ordinary immutable local otherwise, and a plain
temporary is an assign-once binding (ADR-012 §2: a second assignment, an assignment inside a
block, a capture before the assignment or no assignment at all is a CompilationError naming the
fix `| var t |`) that reflection cannot rebind either, while a `var` temporary is a mutable cell."
Class {
	#name : #ConformanceExecutionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Execution'
}

{ #category : #tests }
ConformanceExecutionTest >> testMutationSurvivesException [
	<conforms: 'F-34.3-001'>
	| cell log result var attempts |
	cell := OrderedCollection new.
	log := OrderedCollection new.
	result := [
		[ cell add: #before.
		  log add: #body.
		  Error signal: 'after the mutation'.
		  cell add: #notReached.
		  #notReached ]
			ensure: [ log add: #ensure ] ]
		on: Error
		do: [ :exception |
			"The handler runs above the signal context (§5.1): the mutation is already
			visible and the ensure: block has not run yet."
			log add: #handler.
			self assert: cell asArray = #(#before) asArray.
			exception return: #handled ].
	self assert: result == #handled.
	"A language exception undoes no preceding ordinary mutation; the statement after the
	signal never ran."
	self assert: cell asArray = #(#before) asArray.
	"Handler first, then the unwinding runs the ensure: block exactly once."
	self assert: log asArray = #(#body #handler #ensure) asArray.
	"retry re-evaluates the protected block without undoing the mutations of the earlier
	attempts."
	attempts := 0.
	[ attempts := attempts + 1.
	  cell add: attempts.
	  attempts < 3 ifTrue: [ Error signal: 'again' ].
	  attempts ]
		on: Error
		do: [ :exception | exception retry ].
	self assert: attempts = 3.
	self assert: cell asArray = #(#before 1 2 3) asArray
]

{ #category : #tests }
ConformanceExecutionTest >> testUnwindBlocksRunOnceAndOnlyWhenCurtailed [
	| log |
	log := OrderedCollection new.
	"Normal completion: ensure: runs once, ifCurtailed: not at all (§8.3)."
	self assert: ([ [ #value ] ifCurtailed: [ log add: #curtailed ] ] ensure: [ log add: #ensure ]) == #value.
	self assert: log asArray = #(#ensure) asArray.
	"An exception return curtails both, innermost first; the handler has decided before
	either runs."
	[ [ [ Error signal: 'curtail' ] ifCurtailed: [ log add: #curtailed ] ] ensure: [ log add: #ensure ] ]
		on: Error
		do: [ :exception | log add: #handler. exception return: nil ].
	self assert: log asArray = #(#ensure #handler #curtailed #ensure) asArray
]

{ #category : #tests }
ConformanceExecutionTest >> testNonLocalReturnIntoDeadHomeSignalsCannotReturn [
	| escaped log |
	escaped := self escapingReturnBlock.
	self should: [ escaped value: 1 ] raise: CannotReturn.
	"The failed return returns nowhere and cancels nothing (§5.4): the process continues, the
	handler decides and the surrounding ensure: block runs afterwards."
	log := OrderedCollection new.
	[ [ escaped value: 2. log add: #notReached ] ensure: [ log add: #ensure ] ]
		on: CannotReturn
		do: [ :exception | log add: #handler. exception return: nil ].
	self assert: log asArray = #(#handler #ensure) asArray.
	"A home activation that is still live accepts the return."
	self assert: (self returnThroughBlock: 7) = 7
]

{ #category : #tests }
ConformanceExecutionTest >> testStoreIntoBindingBlockParameterIsRejectedAtCompileTime [
	"A binding block introduces an immutable local (§6.8.4, ADR-004): the compiler rejects a
	store into its parameter before any code exists, wherever the store occurs."
	self should: [ Compiler evaluate: '[ :x | x := 3 ] value: 4' ] raise: CompilationError.
	self should: [ Compiler evaluate: '[ :x | [ x := 3 ] value ] value: 4' ] raise: CompilationError.
	self should: [ Compiler evaluate: '[ :x | #(1) do: [ :each | x := each ] ] value: 4' ] raise: CompilationError.
	self should: [ Compiler evaluate: '[ :x :y | y := x ] value: 1 value: 2' ] raise: CompilationError.
	"Without the store the form is an ordinary immutable local; its own var temporaries are
	mutable cells (ADR-012)."
	self assert: (Compiler evaluate: '[ :x | x + 1 ] value: 4') = 5.
	self assert: (Compiler evaluate: '[ :x | | var t | t := x. t := t * 2. t ] value: 4') = 8.
	self assert: ([ :x | x * x ] value: 6) = 36.
	"Object>>printString computes its builder through a binding block."
	self assert: (Array with: 3 with: 1 with: 2) printString = '#(3 1 2)'
]

{ #category : #tests }
ConformanceExecutionTest >> testPlainTemporaryIsAnAssignOnceBinding [
	"ADR-012 §2 (the enforced rule of §6.8.4): a plain temporary is bound by exactly one
	assignment statement of its own scope, before any read or capture. Doits compile under the
	#immutable policy (ADR-012 §6), so Compiler evaluate: shows the rule (the compiler's message
	names the fix, declare `| var t |`; manytalk build reports it with file and line)."
	self should: [ Compiler evaluate: '| t | t := 1. t := 2. t' ] raise: CompilationError.
	self should: [ Compiler evaluate: '| t | #(1 2) do: [ :each | t := each ]. t' ] raise: CompilationError.
	self should: [ Compiler evaluate: '| t | true ifTrue: [ t := 1 ]. t' ] raise: CompilationError.
	self should: [ Compiler evaluate: '| t b | b := [ t ]. t := 1. b value' ] raise: CompilationError.
	self should: [ Compiler evaluate: '| t | t := t' ] raise: CompilationError.
	self should: [ Compiler evaluate: '| t | ^ t' ] raise: CompilationError.
	self should: [ Compiler evaluate: '| t := 1 | t := 2. t' ] raise: CompilationError.
	"The compiler's message reaches the evaluator with the fix it names."
	self assert: (([ Compiler evaluate: '| t | t := 1. t := 2. t' ]
		on: CompilationError
		do: [ :error | error return: error messageText ]) includesSubstring: 'var t').
	"The three forms: an assign-once binding, an initialised binding, a mutable cell."
	self assert: (Compiler evaluate: '| t | t := 3. t + 1') = 4.
	self assert: (Compiler evaluate: '| t := 3 var u | u := t. u := u + 1. u') = 4.
	self assert: (Compiler evaluate: '| var t | #(1 2) do: [ :each | t := each ]. t') = 2.
	self assert: (Compiler evaluate: '| var t | t') isNil.
	"A binding captured by a block is imported by copy: the block sees the value it was bound to."
	self assert: (Compiler evaluate: '| t | t := 5. [ t * 2 ] value') = 10
]

{ #category : #tests }
ConformanceExecutionTest >> testReflectiveStoreIntoBindingIsRejected [
	"An assign-once temporary is a #binding slot (ADR-012 §5): tempAt:put: fails with
	ImmutableError as for an argument and the binding keeps its value; a var cell is a #temporary
	slot that reflection may write."
	self should: [ self storeIntoBinding ] raise: ImmutableError.
	self assert: self storeIntoCell = 99
]

{ #category : #tests }
ConformanceExecutionTest >> testReflectiveStoreIntoArgumentIsRejected [
	"Arguments are immutable bindings through reflection as well (§6.8.4, ADR-004):
	tempAt:put: on an argument slot fails with ImmutableError and the binding keeps its value."
	self should: [ self storeIntoArgument: 1 ] raise: ImmutableError.
	self assert: (self readArgumentReflectively: 5) = 5
]

{ #category : #fixtures }
ConformanceExecutionTest >> escapingReturnBlock [
	"A block whose ^ targets this activation, which has returned by the time the block runs."
	^ [ :value | ^ value ]
]

{ #category : #fixtures }
ConformanceExecutionTest >> returnThroughBlock: anObject [
	"Return anObject from this method through a real closure (do: is a message send)."
	(Array with: anObject) do: [ :each | ^ each ].
	^ #notReached
]

{ #category : #fixtures }
ConformanceExecutionTest >> storeIntoBinding [
	"Slot 1 is the assign-once binding bound (ADR-012 §5)."
	| bound |
	bound := 5.
	thisContext tempAt: 1 put: 99.
	^ bound
]

{ #category : #fixtures }
ConformanceExecutionTest >> storeIntoCell [
	"Slot 1 is the mutable cell cell (ADR-012 §5)."
	| var cell |
	cell := 5.
	thisContext tempAt: 1 put: 99.
	^ cell
]

{ #category : #fixtures }
ConformanceExecutionTest >> storeIntoArgument: anArgument [
	"Arguments occupy the first temporary slots (ADR-004), so slot 1 is anArgument."
	thisContext tempAt: 1 put: 99.
	^ anArgument
]

{ #category : #fixtures }
ConformanceExecutionTest >> readArgumentReflectively: anArgument [
	^ thisContext tempAt: 1
]
