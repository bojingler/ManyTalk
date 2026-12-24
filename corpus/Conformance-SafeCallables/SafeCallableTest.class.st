"Conformance tests for safe callables (spec §6.9): construction validation (§6.9.3, §6.9.6,
§6.9.9), invocation-private environments from an immutable template (§6.9.4), synchronous
invocation in the caller's process with the caller's dynamic bindings, handlers and allocation
domain (§6.9.5), and the limits of reflection (§6.9.7). Callable bodies never mention self: the
receiver of a test is process-owned mutable storage, which construction rejects (asserted in
testImmutableBindingsDoNotBypassValidation)."
Class {
	#name : #SafeCallableTest,
	#superclass : #TestCase,
	#category : 'Conformance-SafeCallables'
}

{ #category : #tests }
SafeCallableTest >> testImmutableBindingsDoNotBypassValidation [
	<conforms: 'F-34.3-144'>
	<expectsBoundaryRejection>
	| scaled |
	"An immutable binding is copied after validation (§6.8.4, §6.9.3): a value or a read-only
	literal is admissible, process-owned mutable storage is not, however immutable the binding."
	scaled := [ :factor | [ :x | x * factor ] asSafeCallable ] value: 3.
	self assert: (scaled value: 2) = 6.
	self assert: (scaled captureNames includes: #factor).
	self assert: ([ :text | [ text size ] asSafeCallable ] value: 'abc') value = 3.
	self assert: ([ :items | [ items size ] asSafeCallable ] value: #(1 2 3)) value = 3.
	self should: [ [ :cell | [ cell add: 1 ] asSafeCallable ] value: OrderedCollection new ] raise: InvalidCapture.
	self should: [ [ :cell | [ cell size ] asSafeCallable ] value: (Array new: 2) ] raise: InvalidCapture.
	self should: [ [ :cell | [ cell at: 1 ] asSafeCallable ] value: (Array with: 'abc') ] raise: InvalidCapture.
	"Lexical self is an immutable binding to a process-owned receiver and is rejected alike."
	self should: [ [ self selector ] asSafeCallable ] raise: InvalidCapture
]

{ #category : #tests }
SafeCallableTest >> testMutableCapturesRequireExplicitSnapshots [
	<conforms: 'F-34.3-145'>
	<expectsBoundaryRejection>
	| var counter callable |
	counter := 5.
	"A mutable lexical cell without a snapshot policy fails construction before any handle
	exists (§6.9.3, §6.9.9)."
	self should: [ [ counter ] asSafeCallable ] raise: InvalidCapture.
	self should: [ [ counter + 1 ] asSafeCallable ] raise: InvalidCapture.
	self should: [ [ counter := 9 ] asSafeCallable ] raise: InvalidCapture.
	"A nested block's dependency on the cell needs the same policy."
	self should: [ [ #(1) collect: [ :each | each + counter ] ] asSafeCallable ] raise: InvalidCapture.
	self assert: counter = 5.
	callable := [ counter * 2 ] asSafeCallableUnder: #(counter).
	self assert: callable value = 10.
	self assert: callable captureNames = #(counter) asArray
]

{ #category : #tests }
SafeCallableTest >> testEachInvocationReceivesPrivateCells [
	<conforms: 'F-34.3-148'>
	| var counter callable maker first second |
	counter := 0.
	callable := [ counter := counter + 1. counter ] asSafeCallableUnder: #(counter).
	"Every invocation starts with its own cell: the increment of one invocation reaches
	neither another invocation nor the source cell (§6.9.4)."
	self assert: callable value = 1.
	self assert: callable value = 1.
	self assert: counter = 0.
	"Two environments alive at once are distinct as well: the closures answered by two
	invocations each count in their own cell."
	maker := [ [ :increment | counter := counter + increment. counter ] ] asSafeCallableUnder: #(counter).
	first := maker value.
	second := maker value.
	self assert: (first value: 1) = 1.
	self assert: (first value: 1) = 2.
	self assert: (second value: 10) = 10.
	self assert: (first value: 1) = 3.
	self assert: (second value: 10) = 20.
	self assert: counter = 0.
	self assert: callable value = 1
]

{ #category : #tests }
SafeCallableTest >> testRepeatedInvocationStartsFromTemplate [
	<conforms: 'F-34.3-149'>
	| var counter callable |
	counter := 0.
	callable := [ counter := counter + 1. counter ] asSafeCallableUnder: #(counter).
	"The template recorded the cell's contents at construction; later changes of the source
	cell and assignments inside invocations leave it alone (§6.9.4)."
	counter := 100.
	self assert: callable value = 1.
	self assert: callable value = 1.
	counter := -5.
	self assert: callable value = 1.
	self assert: counter = -5
]

{ #category : #tests }
SafeCallableTest >> testSynchronousInvocationPreservesProcessIdentity [
	<conforms: 'F-34.3-150'>
	| callable |
	callable := [ Processor activeProcess ] asSafeCallable.
	"Invocation is synchronous in the invoking process (§6.9.5): the body observes the
	caller's Process, not the constructor's context or a child."
	self assert: callable value == Processor activeProcess.
	self assert: callable value isActiveProcess.
	self assert: callable numArgs = 0.
	self assert: ([ :n | n * 2 ] asSafeCallable value: 21) = 42
]

{ #category : #tests }
SafeCallableTest >> testInvocationUsesCallerDynamicBindingsHandlersAndAllocationDomain [
	<conforms: 'F-34.3-151'>
	| reader signaller resumer domainReader allocator region outer var member stranger |
	"Dynamic bindings: the body reads the binding the invoking process has established."
	reader := [ ConformanceDynamicContext current value ] asSafeCallable.
	self assert: reader value == #unbound.
	ConformanceDynamicContext current value: #bound during: [ self assert: reader value == #bound ].
	self assert: reader value == #unbound.
	"Handlers: an exception signalled in the body reaches the caller's handler, and a
	resumption returns into the body (§6.9.5)."
	signaller := [ 1 / 0 ] asSafeCallable.
	self should: [ signaller value ] raise: ZeroDivide.
	self assert: ([ signaller value ] on: ZeroDivide do: [ :exception | exception return: #caught ]) == #caught.
	resumer := [ (Notification signal: 'ask') ifNil: [ -1 ] ifNotNil: [ :answer | answer + 1 ] ] asSafeCallable.
	self assert: resumer value = -1.
	self assert: ([ resumer value ] on: Notification do: [ :notification | notification resume: 41 ]) = 42.
	"Allocation domain: the body allocates in whatever domain the caller has selected."
	domainReader := [ AllocationDomain current ] asSafeCallable.
	allocator := [ Array new: 1 ] asSafeCallable.
	region := OwnedRegion create.
	outer := AllocationDomain current.
	self assert: domainReader value == outer.
	region allocateDuring: [
		self assert: domainReader value == region control.
		member := allocator value ].
	self assert: domainReader value == outer.
	stranger := allocator value.
	self shouldnt: [ region registerRangeOf: member from: 1 length: 1 ] raise: InvalidFootprint.
	self should: [ region registerRangeOf: stranger from: 1 length: 1 ] raise: InvalidFootprint
]

{ #category : #tests }
SafeCallableTest >> testLexicalNonLocalReturnRejectedBeforeConstruction [
	<conforms: 'F-34.3-152'>
	"A ^ anywhere in the block or its nested blocks, reachable or not, fails construction
	before a handle exists (§6.9.6); none of these returns leaves this method."
	self should: [ [ ^ #escaped ] asSafeCallable ] raise: InvalidCapture.
	self should: [ [ :x | x > 0 ifTrue: [ ^ x ]. 0 ] asSafeCallable ] raise: InvalidCapture.
	self should: [ [ #(1 2) do: [ :each | ^ each ] ] asSafeCallable ] raise: InvalidCapture.
	self should: [ [ false ifTrue: [ ^ #unreachable ]. #reached ] asSafeCallable ] raise: InvalidCapture.
	self assert: [ ^ #escaped ] compiledBlock hasNonLocalReturn.
	self deny: [ #stays ] compiledBlock hasNonLocalReturn.
	"Methods the body sends keep their own return semantics: detect: returns from itself."
	self assert: ([ #(1 2 3) detect: [ :each | each > 1 ] ] asSafeCallable value) = 2
]

{ #category : #tests }
SafeCallableTest >> testReflectionCannotRecoverSourceCellsOrOmittedBindings [
	<conforms: 'F-34.3-153'>
	| secret var counter callable mutator |
	secret := OrderedCollection new.
	counter := 3.
	callable := [ :increment | counter + increment ] asSafeCallableUnder: #(counter).
	self assert: (callable value: 1) = 4.
	"Reflection exposes the callable kind, the arity and the capture names (§6.9.7) ..."
	self assert: callable class == SafeCallable.
	self assert: callable numArgs = 1.
	self assert: callable captureNames = #(counter) asArray.
	"... but neither omitted bindings nor the source receiver, and no slot reaches the
	protected representation."
	self deny: (callable captureNames includes: #secret).
	self deny: (callable captureNames includes: #self).
	self assert: callable class instanceVariableNames isEmpty.
	self should: [ callable instVarAt: 1 ] raise: Error.
	self should: [ callable instVarAt: 1 put: secret ] raise: Error.
	"The source cell is not reachable through an invocation either: private assignments
	stay private."
	mutator := [ counter := counter + 10. counter ] asSafeCallableUnder: #(counter).
	self assert: mutator value = 13.
	self assert: mutator value = 13.
	self assert: counter = 3.
	self assert: secret isEmpty
]

{ #category : #tests }
SafeCallableTest >> testCapturedSharedReferenceKeepsItsMode [
	<conforms: 'F-34.3-147'>
	| shared ro writer reader rwWriter |
	shared := SharedStorage size: 2 initial: 0.
	ro := shared readOnly.
	"A read-only SharedReference is a protocol object a safe callable may capture (§6.9.3,
	ADR-011 C.5); the capture keeps its mode: a write through it fails with OwnershipError
	before the slot is touched."
	writer := [ :i | ro at: i put: 9 ] asSafeCallable.
	self should: [ writer value: 1 ] raise: OwnershipError.
	self assert: (shared at: 1) equals: 0.
	reader := [ :i | ro at: i ] asSafeCallable.
	shared at: 1 put: 5.
	self assert: (reader value: 1) equals: 5.
	"A read-write capture still writes."
	rwWriter := [ :i | shared at: i put: 7 ] asSafeCallable.
	rwWriter value: 2.
	self assert: (shared at: 2) equals: 7.
	self assert: (reader value: 2) equals: 7.
	"The callable itself is repeatedly shareable: it may be stored in shared storage."
	shared at: 1 put: reader.
	self assert: ((shared at: 1) value: 2) equals: 7.
	self assert: (writer boundaryAssessmentFor: #shared mode: #repeatedSharing) == #admissible
]

{ #category : #tests }
SafeCallableTest >> testCallableResultsAreValidatedAtTheBoundary [
	<conforms: 'F-34.3-157'>
	| producer sizer shared |
	producer := [ OrderedCollection new ] asSafeCallable.
	sizer := [ OrderedCollection new size ] asSafeCallable.
	"Invocation results are ordinary results of the invoking process: an owned collection is
	fine locally ..."
	self assert: producer value isEmpty.
	self assert: producer value class == OrderedCollection.
	"... and undergoes the boundary validation of whatever boundary it later reaches (§6.9.8):
	the preliminary assessment and the shared-storage write agree."
	self assert: (producer value boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible.
	self assert: (sizer value boundaryAssessmentFor: #shared mode: #repeatedSharing) == #admissible.
	shared := SharedStorage size: 1 initial: nil.
	self should: [ shared at: 1 put: producer value ] raise: BoundaryViolation.
	self assert: (shared at: 1) isNil.
	shared at: 1 put: sizer value.
	self assert: (shared at: 1) equals: 0
]

{ #category : #tests }
SafeCallableTest >> testOrdinaryCapturedBlockIsInadmissibleWithoutConversion [
	<conforms: 'F-34.3-143'>
	| var block callable future |
	"§34.3 'ordinary captured blocks remaining inadmissible without explicit conversion'
	(§6.9.1–6.9.2, §7.5; ADR-011 C.5 'BlockClosure: reject'): an ordinary block is rejected at
	every boundary however it is bound — snapshotted into a child (BoundaryViolation before
	acceptance), stored into shared storage, assessed, or answered as a future's result (the
	future fails with the safe boundary failure, which value delivers typed as BoundaryViolation,
	ADR-011 F.3) — while its asSafeCallable conversion crosses and answers the same value, as a
	capture and as a result."
	block := [ :x | x + 1 ].
	self should: [ [ block value: 1 ] futureUnder: #(block) ] raise: BoundaryViolation.
	self should: [ (SharedStorage size: 1 initial: nil) at: 1 put: block ] raise: BoundaryViolation.
	self assert: (block boundaryAssessmentFor: #child mode: #repeatedSharing) == #inadmissible.
	future := [ [ 1 ] ] future.
	self should: [ future value ] raise: BoundaryViolation.
	self assert: future isFailed.
	callable := block asSafeCallable.
	self assert: ([ callable value: 1 ] future) value = 2.
	self assert: [ [ 1 ] asSafeCallable ] future value value = 1.
	self assert: (callable boundaryAssessmentFor: #child mode: #repeatedSharing) == #admissible
]

{ #category : #tests }
SafeCallableTest >> testOwnedAndOwnerBoundCapturesAreRejected [
	<conforms: 'F-34.3-146'>
	| var owned var control var task |
	"§34.3 'owned, borrowed, and actor-exclusive captures being rejected' (§6.9.3; ADR-011
	C.5): a snapshotted process-owned collection, a region control capability and a task
	control handle each fail construction with InvalidCapture before any handle exists, and the
	captured objects are untouched. The borrowed leg is testBorrowedCapturesAreRejected (M4),
	the actor-exclusive leg ActorIsolationTest's (M3); a transfer receiver is a non-authorizing
	reference that crosses (ConformanceTransferTest >> testTransferReceiverCaptureGrantsObservationOnly)."
	owned := OrderedCollection with: 1.
	control := OwnedRegion create control.
	task := Task execute: [ 2 ].
	self should: [ [ owned size ] asSafeCallableUnder: #(owned) ] raise: InvalidCapture.
	self should: [ [ control descriptor ] asSafeCallableUnder: #(control) ] raise: InvalidCapture.
	self should: [ [ task observation ] asSafeCallableUnder: #(task) ] raise: InvalidCapture.
	self should: [ [ :c | [ c size ] asSafeCallable ] value: owned ] raise: InvalidCapture.
	self should: [ [ :t | [ t cancel ] asSafeCallable ] value: task ] raise: InvalidCapture.
	self assert: owned size = 1.
	self assert: task observation value = 2
]

{ #category : #tests }
SafeCallableTest >> testBorrowedCapturesAreRejected [
	<conforms: 'F-34.3-146'>
	| region data log |
	"§34.3 'owned, borrowed, and actor-exclusive captures being rejected' (§6.9.3, §6.8.7,
	§4.15.4; ADR-018 M.2), the borrowed leg: a structured child holding an exclusive borrow of
	its owner's Array reads and writes it, but a safe callable it builds over the borrowed
	storage — captured as an immutable binding or snapshotted from a var cell — fails
	construction with InvalidCapture before any handle exists: a safe callable is repeatedly
	shareable, and borrowed authority is the borrower's alone, for the borrow's lifetime. A
	callable over a value the child read from the storage is admitted; the refused
	constructions leave the storage as it was."
	region := OwnedRegion create.
	data := region allocateDuring: [ Array with: 7 with: 8 ].
	log := SharedStorage size: 4 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [
				| var cell |
				log at: 1 put: (data at: 1).
				log at: 2 put: ([ [ data at: 1 ] asSafeCallable. #constructed ] on: InvalidCapture do: [ :e | e return: #InvalidCapture ]).
				cell := data.
				log at: 3 put: ([ [ cell size ] asSafeCallableUnder: #(cell). #constructed ] on: InvalidCapture do: [ :e | e return: #InvalidCapture ]).
				log at: 4 put: ([ :seven | [ seven + 1 ] asSafeCallable ] value: (data at: 1)) value.
				data at: 2 put: #borrower.
				#done ]
			under: (BorrowRequest exclusive: region control wholeRegionFootprint).
		scope join ].
	self assert: 7 equals: (log at: 1).
	self assert: #InvalidCapture equals: (log at: 2).
	self assert: #InvalidCapture equals: (log at: 3).
	self assert: 8 equals: (log at: 4).
	self assert: 7 equals: (data at: 1).
	self assert: #borrower equals: (data at: 2)
]

{ #category : #tests }
SafeCallableTest >> testInvocationArityIsChecked [
	| callable |
	callable := [ :x | x ] asSafeCallable.
	self assert: callable numArgs = 1.
	self should: [ callable value ] raise: Error.
	self should: [ callable value: 1 value: 2 ] raise: Error.
	self assert: (callable value: #ok) == #ok.
	self assert: (callable valueWithArguments: #(#ok)) == #ok
]

{ #category : #tests }
SafeCallableTest >> testOneCallableAnswersAlikeFromEveryProcess [
	<conforms: 'F-34.3-148'>
	<conforms: 'F-34.3-149'>
	| base step zero shared private expected total futures |
	"Slice WS-K91 (ADR-011 D.1's amendment): a callable whose template holds immutable bindings
	only runs every invocation in one read-only environment the runtime built with the template;
	one with a snapshotted cell builds its own per invocation (§6.9.4). Physically shared or not,
	the environments stay separate logically (§6.8.2): both callables, their captures two scopes
	deep, answer alike invoked in turn, from a parallel collection's invocations on every worker
	(whose common callable shares its environment too), from a reduction's, and from many
	futures at once — and the private cell's increments stay in their invocation."
	base := 1000.
	step := 7.
	zero := 0.
	shared := #(1) inject: nil into: [ :unused :each | [ :x | x * step + base + each ] asSafeCallable ].
	private := #(1) inject: nil into: [ :unused :each |
		| var offset |
		offset := 0.
		[ :x | offset := offset + 1. x * step + base + each + offset - 1 ] asSafeCallableUnder: #(offset) ].
	expected := ((1 to: 300) collect: [ :x | x * step + base + 1 ]) asArray.
	total := expected inject: 0 into: [ :sum :each | sum + each ].
	self assert: expected equals: ((1 to: 300) collect: [ :x | shared value: x ]) asArray.
	self assert: expected equals: ((1 to: 300) collect: [ :x | private value: x ]) asArray.
	self assert: expected equals: ((1 to: 300) parallelCollect: [ :x | shared value: x ]) asArray.
	self assert: expected equals: ((1 to: 300) parallelCollect: [ :x | private value: x ]) asArray.
	self assert: expected equals: ((1 to: 300) parallelCollect: [ :x | x * step + base + 1 ]) asArray.
	self assert: total equals: (expected parallelReduceFixed: [ :a :b | a + b + zero ] initial: 0).
	futures := (1 to: 8) collect: [ :k |
		[ (1 to: 300) inject: 0 into: [ :sum :x | sum + (shared value: x) + (private value: x) ] ] future ].
	futures do: [ :each | self assert: total * 2 equals: each value ]
]

{ #category : #tests }
SafeCallableTest >> testAnInvocationsFramesReadAsAnyOthers [
	<conforms: 'F-34.3-153'>
	| scale log walker raiser resumer guarded through walked caught stack |
	"Slice WS-K91: what reads an invocation's frames — a walk through Context >> sender and the
	activation's reflection, a handler outside the invocation for an exception signalled in it,
	the test runner's stack of that signal, a resumption into the body, an unwinding through it
	running its ensure: block, a non-local return through it to a live home and one to a dead
	home — reads a callable that shares its environment (all of these capture scale, an
	immutable binding) as one that builds its own (§6.9.5, §6.9.7)."
	scale := 3.
	log := SharedStorage size: 1 initial: 0.
	walker := [ :outer |
		| var context var depth |
		depth := 0.
		context := thisContext.
		[ context notNil and: [ context ~~ outer ] ] whileTrue: [ depth := depth + 1. context := context sender ].
		{ depth > 0. context == outer. thisContext tempNames. (thisContext tempAt: 1) == outer. thisContext method isKindOf: CompiledBlock. scale } ] asSafeCallable.
	walked := walker value: thisContext.
	self assert: { true. true. #(#scale) asArray. true. true. 3 } equals: walked.
	self assert: walked equals: (walker value: thisContext).
	raiser := [ :x | x > 0 ifTrue: [ Error signal: 'scaled ', (x * scale) printString ]. x * scale ] asSafeCallable.
	caught := [ raiser value: 2 ] on: Error do: [ :e | e return: e messageText ].
	self assert: 'scaled 6' equals: caught.
	self assert: 0 equals: (raiser value: 0).
	stack := [ raiser value: 2 ] on: Error do: [ :e | e return: (TestRunner stackTextOf: e in: self) ].
	self assert: (stack includesSubstring: 'testAnInvocationsFramesReadAsAnyOthers').
	resumer := [ (Notification signal: 'ask') ifNil: [ -1 ] ifNotNil: [ :answer | answer * scale ] ] asSafeCallable.
	self assert: 21 equals: ([ resumer value ] on: Notification do: [ :notification | notification resume: 7 ]).
	guarded := [ [ Error signal: 'unwound' ] ensure: [ log at: 1 put: scale ] ] asSafeCallable.
	self assert: 'unwound' equals: ([ guarded value ] on: Error do: [ :e | e return: e messageText ]).
	self assert: 3 equals: (log at: 1).
	through := [ :aBlock | aBlock value * scale ] asSafeCallable.
	self assert: #returned equals: (self returnThrough: through).
	self should: [ through value: self deadReturnBlock ] raise: CannotReturn.
	self assert: 12 equals: (through value: [ 4 ])
]

{ #category : #helpers }
SafeCallableTest >> returnThrough: aCallable [
	"A non-local return from the argument block, through the callable's activation, to this
	method's live activation."
	aCallable value: [ ^ #returned ].
	^ #notReturned
]

{ #category : #helpers }
SafeCallableTest >> deadReturnBlock [
	"A block whose home activation has returned: its ^ cannot return (§6.8.8)."
	^ [ ^ #dead ]
]
