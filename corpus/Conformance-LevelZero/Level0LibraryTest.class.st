"Restricted Level 0 over slice WS-L1c's library hot paths (ADR-022 B.2, B.3, C.5; ADR-009 P8–P11,
D9: the corpus is written for Level 0): String >> , joining through the builder's primitives
(slice WS-K68), SortedCollection >> add: and Bag >> add:, run by a pure send on objects the
attempt allocates, are accepted — no guard drops the attempt — and answer what the reference
execution answers. Not a row: a check beside the stage-7 matrix (K.3), run only under the
session flag, as every test of the package."
Class {
	#name : #Level0LibraryTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #tests }
Level0LibraryTest >> testTheLibraryHotPathsRunInsideAnAcceptedAttempt [
	| before answer after |
	"ADR-022 C.5: the candidate send libraryHotPathsOf: 200 joins 200 strings with String >> , ,
	adds 200 residues to a SortedCollection and 200 to a Bag, all of them the attempt's own
	objects; the attempt was accepted, no guard dropped one, and the answer is the reference
	execution's — the text's size, the residues in order, the count of one residue. The predictor is forgotten first
	(Level0Case), so the send is a candidate in every seed."
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	answer := Level0Fixture libraryHotPathsOf: 200.
	after := RuntimeDiagnostics levelZero.
	self assert: 400 equals: (answer at: 1).
	self assert: ((1 to: 200) collect: [ :i | i \\ 7 ]) asArray sorted equals: (answer at: 2).
	self assert: 67 equals: (answer at: 3).
	self assert: (self delta: #attempts from: before to: after) >= 1.
	self assert: (self delta: #accepted from: before to: after) >= 1.
	self assert: 0 equals: (self delta: #droppedByGuard from: before to: after)
]
