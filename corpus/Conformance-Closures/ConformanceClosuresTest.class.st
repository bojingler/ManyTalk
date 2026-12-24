"Conformance tests for the capture engine at closure boundaries (spec §6.8.3–6.8.8, §7; ADR-011
D.1): unused receivers and temporaries are not imported (F-34.3-035), a mutable cell needs a
snapshot policy (F-34.3-036), reflection sees the imported bindings only (F-34.3-041) — asserted
through safe-callable construction, which shares the engine with independent creation — and the
child-creation legs of those rows together with F-34.3-034, 037, 038, 042 and the future leg of
F-34.3-157, written against BlockClosure >> future, futureUnder: (the one plan argument of
ADR-013; the specification writes futureSnapshotting:, §6.8.6) and Future >> awaitOutcome
(ADR-011 H.1). My receiver is process-owned mutable storage, which every boundary rejects
(F-34.3-034). Since ADR-012 a plain temporary is an assign-once binding, imported by copy without
a plan; the snapshot rows (036, 037, 038) declare their cells `| var counter |` so that they keep
exercising the snapshot policy.

Stage 4 (ADR-018 F.2, B.9; WS-D4's skeletons of round 1, which run since WS-F3.6, ADR-018 N):
the common snapshot of a parallel collection — taken once at admission, a private
cell per callback initialised from it, the source cell unchanged (F-34.3-039, §6.8.6) — and the
difference between borrowing the object a cell refers to and borrowing the cell itself
(R-6.8.5-01, §6.8.5): a borrow of the referent's storage authorizes its contents while the child's
binding stays a snapshot, and a borrowed-binding request for a lexical cell is InvalidCapture
before acceptance, which §6.8.5 permits ('A facility need not support every live-cell
representation')."
Class {
	#name : #ConformanceClosuresTest,
	#superclass : #TestCase,
	#instVars : [ 'count' ],
	#category : 'Conformance-Closures'
}

{ #category : #fixture }
ConformanceClosuresTest >> helper [
	^ 7
]

{ #category : #tests }
ConformanceClosuresTest >> testUnusedBindingsAreNotImportedBySafeCallable [
	<conforms: 'F-34.3-035'>
	| secret callable manifest |
	secret := OrderedCollection new.
	count := 5.
	"A block that uses neither self nor the owned temporaries of its method captures nothing:
	the manifest names neither, construction imports nothing, the result is 7."
	callable := [ 3 + 4 ] asSafeCallable.
	self assert: callable value equals: 7.
	self assert: callable captureNames isEmpty.
	manifest := [ 3 + 4 ] compiledBlock captureManifest.
	self assert: manifest immutableBindings isEmpty.
	self assert: manifest mutableCells isEmpty.
	self deny: manifest referencesSelf.
	self deny: (manifest includesBinding: #secret).
	self assert: secret isEmpty
]

{ #category : #tests }
ConformanceClosuresTest >> testUnusedBindingsAreNotImportedByFuture [
	<conforms: 'F-34.3-035'>
	"§34.3 'unused owned bindings not imported': the owned receiver and the unused owned
	temporaries are not part of the manifest, so the spawn is accepted (ADR-011 D.1)."
	| secret |
	secret := OrderedCollection new.
	count := 5.
	self assert: [ 3 + 4 ] future value equals: 7.
	self assert: secret isEmpty
]

{ #category : #tests }
ConformanceClosuresTest >> testOwnedReceiverIsRejectedAtCreation [
	<conforms: 'F-34.3-034'>
	"§34.3 'process-owned self rejected at independent closure acceptance' (ADR-011 D.1): self
	is an immutable binding to a process-owned receiver and fails validation at creation; a value
	receiver passes. The safe-callable leg is SafeCallableTest >> testImmutableBindingsDoNotBypassValidation."
	<expectsBoundaryRejection>
	self should: [ [ self helper ] future ] raise: BoundaryViolation.
	self should: [ [ self ] future ] raise: BoundaryViolation.
	self assert: ([ :x | [ x size ] future value ] value: 'abc') equals: 3
]

{ #category : #tests }
ConformanceClosuresTest >> testMutableCellNeedsASnapshotPolicy [
	<conforms: 'F-34.3-036'>
	<expectsBoundaryRejection>
	| var counter unknown := #(counter nope) |
	counter := 0.
	"A mutable cell the block (or a nested block) uses must be named by the plan; otherwise
	construction fails with InvalidCapture before any handle exists."
	self should: [ [ counter + 1 ] asSafeCallable ] raise: InvalidCapture.
	self should: [ [ #(1) collect: [ :each | each + counter ] ] asSafeCallable ] raise: InvalidCapture.
	self assert: ([ counter + 1 ] asSafeCallableUnder: #(counter)) value equals: 1.
	"A CapturePlan is accepted in place of the literal name array (ADR-013); a plan with borrow
	or allocation requests is InvalidCapture before construction (a safe callable is not a
	structured child, §4.21.2; ADR-011 D.1), and so is a name the block does not capture —
	held in a binding here, because manytalk lint reports an unknown name in a literal plan.
	An argument that is not a plan fails its conversion (asCapturePlan) with InvalidArgument."
	self assert: ([ counter + 1 ] asSafeCallableUnder: (CapturePlan snapshotting: #(counter))) value equals: 1.
	self should: [ [ counter + 1 ] asSafeCallableUnder: (CapturePlan snapshotting: #() borrowing: #(counter) allocating: nil) ] raise: InvalidCapture.
	self should: [ [ counter + 1 ] asSafeCallableUnder: (CapturePlan snapshotting: #(counter) borrowing: nil allocating: #(growth)) ] raise: InvalidCapture.
	self should: [ [ counter + 1 ] asSafeCallableUnder: unknown ] raise: InvalidCapture.
	self should: [ [ counter + 1 ] asSafeCallableUnder: 3 ] raise: InvalidArgument.
	self assert: counter equals: 0
]

{ #category : #tests }
ConformanceClosuresTest >> testMutableCellNeedsASnapshotPolicyForFuture [
	<conforms: 'F-34.3-036'>
	"§34.3 'mutable captures requiring an explicit plan': an unnamed mutable cell is
	InvalidCapture before acceptance; the plan of futureUnder: names it (ADR-011 D.1, ADR-013)."
	<expectsBoundaryRejection>
	| var counter |
	counter := 0.
	self should: [ [ counter + 1 ] future ] raise: InvalidCapture.
	self assert: ([ counter + 1 ] futureUnder: #(counter)) value equals: 1
]

{ #category : #tests }
ConformanceClosuresTest >> testSnapshotIsReadAtCreation [
	<conforms: 'F-34.3-037'>
	"§34.3 'snapshot read at creation' (the safe-callable form is F-34.3-149): the cell is
	read once at creation and the child's cell is private."
	| var counter future |
	counter := 5.
	future := [ counter + 1 ] futureUnder: #(counter).
	counter := 100.
	self assert: future value equals: 6.
	self assert: counter equals: 100
]

{ #category : #tests }
ConformanceClosuresTest >> testSnapshotCopiesNoReferents [
	<conforms: 'F-34.3-038'>
	"§34.3 'snapshots copying no referents' (ADR-011 D.1): snapshotting an owned collection
	is rejected, a read-only shared reference is imported as is and its writes still fail."
	| var owned var ro |
	owned := OrderedCollection new.
	ro := (SharedStorage size: 1 initial: 4) readOnly.
	self should: [ [ owned size ] futureUnder: #(owned) ] raise: BoundaryViolation.
	self assert: ([ ro at: 1 ] futureUnder: #(ro)) value equals: 4.
	self assert: ([ ro at: 1 put: 5 ] futureUnder: #(ro)) awaitOutcome isFailed
]

{ #category : #tests }
ConformanceClosuresTest >> testReflectionSeesImportedBindingsOnly [
	<conforms: 'F-34.3-041'>
	| secret counter callable |
	secret := OrderedCollection new.
	counter := 3.
	"The template of a boundary environment holds the imported bindings only (§6.8.4): the
	capture names are what reflection may see; the home receiver and the omitted temporaries
	are not part of it."
	callable := [ :x | counter + x ] asSafeCallable.
	self assert: callable captureNames equals: #(counter) asArray.
	self deny: (callable captureNames includes: #secret).
	self deny: (callable captureNames includes: #self).
	self assert: (callable value: 1) equals: 4.
	self should: [ callable instVarAt: 1 ] raise: Error.
	self assert: secret isEmpty
]

{ #category : #tests }
ConformanceClosuresTest >> testReflectionInsideTheChildSeesImportedBindingsOnly [
	<conforms: 'F-34.3-041'>
	"Reflection inside the child (§28.1; ADR-011 D.1): the activation's environment holds the
	imported bindings only — counter, which the block references (an assign-once binding,
	imported by copy without a plan, ADR-012) — never the omitted temporary secret nor the home
	receiver. The child answers what it found as a Boolean: an owned Array would not cross back
	(§9.4)."
	| secret counter future |
	secret := OrderedCollection new.
	counter := 3.
	future := [ | names |
		names := thisContext tempNames.
		(names includes: #counter) & (names includes: #secret) not & (names includes: #self) not & (counter = 3) ]
			future.
	self assert: future value.
	self assert: secret isEmpty
]

{ #category : #tests }
ConformanceClosuresTest >> testCallableResultCrossingAFutureBoundary [
	<conforms: 'F-34.3-157'>
	"§34.3 'callable results validated at the boundary they reach', the future leg: a safe
	callable's result published through a future is a safe boundary failure (awaitOutcome
	isFailed), the size variant answers 0; the local legs are SafeCallableTest >>
	testCallableResultsAreValidatedAtTheBoundary."
	| producer sizer |
	producer := [ OrderedCollection new ] asSafeCallable.
	sizer := [ OrderedCollection new size ] asSafeCallable.
	self assert: ([ producer value ] future) awaitOutcome isFailed.
	self assert: ([ sizer value ] future) value equals: 0
]

{ #category : #tests }
ConformanceClosuresTest >> testNonLocalReturnInTheChildFailsAfterImport [
	<conforms: 'F-34.3-042'>
	"§34.3 'non-local return failing after import' (§6.8.8): the capture import succeeds, the ^
	meets a dead home in the child and the outcome is a safe CannotReturn failure while this
	method returns normally: for a ^ in the child's block itself and for one in a block that it
	makes, which captures an import (Kernel-Tests ChildReturnTest has the other places)."
	| bound var outcome |
	bound := 1.
	outcome := [ ^ 1 ] future awaitOutcome.
	self assert: outcome isFailed.
	self assert: outcome failureDescription tag == #CannotReturn.
	outcome := [ #(1 2) do: [ :x | ^ bound ]. 2 ] future awaitOutcome.
	self assert: outcome isFailed.
	self assert: outcome failureDescription tag == #CannotReturn
]

{ #category : #tests }
ConformanceClosuresTest >> testCollectionCallbacksGetPrivateCellsFromOneSnapshot [
	<conforms: 'F-34.3-039'>
	| var base results |
	"§34.3 'common collection snapshots with distinct callback-private cells' (§6.8.6: for a
	parallel collection operation, common captured snapshots are established once during operation
	setup and each callback receives a distinct private binding initialised from those captured
	contents; callback arguments are established separately; ADR-018 F.2): base is snapshotted once,
	at admission. Every callback assigns its own cell twice and answers it, starting from the
	snapshot 100 whatever its siblings did — 102, 104, 106 rather than a running sum —, and the
	source cell is unchanged. A later operation snapshots the cell's later contents."
	base := 100.
	results := #(1 2 3)
		parallelCollect: [ :each |
			base := base + each.
			base := base + each.
			base ]
		under: #(base).
	self assert: #(102 104 106) asArray equals: results asArray.
	self assert: 100 equals: base.
	base := 7.
	self assert: #(9) asArray equals: (#(1) parallelCollect: [ :each | base := base + (2 * each). base ] under: #(base)) asArray.
	self assert: 7 equals: base
]

{ #category : #tests }
ConformanceClosuresTest >> testBorrowingACellsReferentIsNotBorrowingTheCell [
	<conforms: 'R-6.8.5-01'>
	| seen region var box footprint |
	"Borrowed lexical cells distinguished from borrowed referents (F-34.3-040 asks it where borrowed
	lexical bindings are provided; ManyTalk refuses them) (§6.8.5: borrowing an
	object referenced by a cell does not also borrow the cell, and borrowing the cell does not also
	borrow the referenced object; §6.8.7: an accepted authority plan may authorize captures of
	storage within its borrowed footprints; ADR-018 B.9): the cell box refers to an Array in a
	region of the test, and a fork borrows the Array's subregion exclusively and snapshots the
	cell. The borrow authorizes the referent's contents — the child writes slot 1 —, while the
	child's binding is a private snapshot: its assignment box := nil leaves the test's cell
	referring to the Array. A request to borrow the lexical cell itself — the cell's name in the
	plan's borrowing facet — is InvalidCapture before acceptance: that fork runs nothing."
	seen := SharedStorage size: 1 initial: nil.
	region := OwnedRegion create.
	box := region allocateDuring: [ Array new: 1 ].
	footprint := region registerSubregionContaining: (Array with: box).
	TaskScope run: [ :scope |
		scope
			fork: [
				box at: 1 put: #writtenThroughTheBorrow.
				box := nil.
				seen at: 1 put: box isNil ]
			under: (#(box) asCapturePlan , (BorrowRequest exclusive: footprint)).
		self
			should: [
				scope
					fork: [ box at: 1 put: #writtenThroughABorrowedCell ]
					under: (CapturePlan snapshotting: nil borrowing: #(box) allocating: nil) ]
			raise: InvalidCapture.
		scope join ].
	self assert: box notNil.
	self assert: #writtenThroughTheBorrow equals: (box at: 1).
	self assert: true equals: (seen at: 1)
]
