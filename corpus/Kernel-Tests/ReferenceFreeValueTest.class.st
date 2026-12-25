"Tests of ADR-016 §2, reference-free values (the ADR-001 amendment). Completion records whether a
completed value holds an identity reference at any depth (FORMAT bit 14), observed here through
the §31 diagnostic RuntimeDiagnostics isReferenceFree:. The boundary engine admits a marked value
at once for every recipient — a child's capture, a future's result for every observer, a shared
cell — without a walk; it walks a value that embeds identity references, whatever its size and depth
(§1.4). Both are exported as themselves in a #completedValue field. Equality and hashing never observe
the mark. The chains of ReferenceFreeLinkFixture are 1000 levels deep. Runs under both executors and in the parallel
soak."
Class {
	#name : #ReferenceFreeValueTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ReferenceFreeValueTest >> megabyteString [
	"A String of 2 raisedTo: 20 characters, built by doubling."
	| builder |
	builder := StringBuilder new.
	builder nextPutAll: 'reference-free'.
	16 timesRepeat: [ builder nextPutAll: builder contents ].
	^ builder contents
]

{ #category : #tests }
ReferenceFreeValueTest >> testCompletionRecordsTheMark [
	"Immediates and the zero-field values nil, true and false."
	#(3 $a nil true false) do: [ :each | self assert: (RuntimeDiagnostics isReferenceFree: each) ].
	"Completed byte and word values."
	self assert: (RuntimeDiagnostics isReferenceFree: 'text').
	self assert: (RuntimeDiagnostics isReferenceFree: #symbol).
	self assert: (RuntimeDiagnostics isReferenceFree: #[1 2 3]).
	self assert: (RuntimeDiagnostics isReferenceFree: 1.5).
	self assert: (RuntimeDiagnostics isReferenceFree: 1073741824 * 1073741824 * 1073741824).
	"Pointer values whose parts are reference-free, at any depth."
	self assert: (RuntimeDiagnostics isReferenceFree: 1 / 3).
	self assert: (RuntimeDiagnostics isReferenceFree: (1 to: 10)).
	self assert: (RuntimeDiagnostics isReferenceFree: #key -> 'value').
	self assert: (RuntimeDiagnostics isReferenceFree: (ReferenceFreeLinkFixture chainOf: 1000 payload: 'x')).
	"An array literal, whose elements are all reference-free, and a value that holds one (ADR-042)."
	self assert: (RuntimeDiagnostics isReferenceFree: #(1 (two 'three') #[4])).
	self assert: (RuntimeDiagnostics isReferenceFree: #key -> #(1 2)).
	"An identity reference anywhere below a value leaves its mark clear — a read-only Array is an
	identity reference too."
	self deny: (RuntimeDiagnostics isReferenceFree: #key -> OrderedCollection new).
	self deny: (RuntimeDiagnostics isReferenceFree: #key -> { 1. 2 } asReadOnlyCopy).
	self deny: (RuntimeDiagnostics isReferenceFree: (ReferenceFreeLinkFixture payload: 1 next: (ReferenceFreeLinkFixture payload: Object next: nil))).
	"Identity objects never carry the mark."
	self deny: (RuntimeDiagnostics isReferenceFree: OrderedCollection new).
	self deny: (RuntimeDiagnostics isReferenceFree: { 1. 2. 3 } asReadOnlyCopy).
	self deny: (RuntimeDiagnostics isReferenceFree: Object)
]

{ #category : #tests }
ReferenceFreeValueTest >> testEqualityAndHashingIgnoreTheMark [
	"The equality key of the fixture is its payload: the two links are equal and hash alike,
	although only one of them is reference-free. They are not == (§1.1, §1.7.1): their next fields,
	outside the key, differ, so their representations do."
	| marked unmarked |
	marked := ReferenceFreeLinkFixture payload: 7 next: nil.
	unmarked := ReferenceFreeLinkFixture payload: 7 next: (ReferenceFreeLinkFixture payload: Object next: nil).
	self assert: (RuntimeDiagnostics isReferenceFree: marked).
	self deny: (RuntimeDiagnostics isReferenceFree: unmarked).
	self assert: marked equals: unmarked.
	self assert: marked hash equals: unmarked hash.
	self deny: marked == unmarked
]

{ #category : #tests }
ReferenceFreeValueTest >> testDeepValueCrossesAFutureBoundary [
	"A chain 1000 levels deep is captured by a child and answered for every observer: both boundaries
	admit it without the walk."
	| chain captured built |
	chain := ReferenceFreeLinkFixture chainOf: 1000 payload: 'link'.
	self assert: (RuntimeDiagnostics isReferenceFree: chain).
	captured := [ chain next ] future value.
	self assert: captured length equals: 999.
	self assert: captured equals: chain next.
	built := [ ReferenceFreeLinkFixture chainOf: 1000 payload: 7 ] future value.
	self assert: built length equals: 1000.
	self assert: (RuntimeDiagnostics isReferenceFree: built).
	self assert: ([ chain length ] future awaitOutcome payload) equals: 1000
]

{ #category : #tests }
ReferenceFreeValueTest >> testLargeValueCrossesASharedCell [
	"A megabyte of text in each of 500 links: stored into a shared cell (validated for repeated
	sharing before the store) and read back by another process."
	| text chain cell |
	text := self megabyteString.
	self assert: text size equals: 14 * (2 raisedTo: 16).
	chain := ReferenceFreeLinkFixture chainOf: 500 payload: text.
	cell := SharedStorage size: 1 initial: nil.
	cell at: 1 put: chain.
	self assert: (cell at: 1) == chain.
	self assert: [ (cell at: 1) length ] future value equals: 500.
	self assert: ([ (cell at: 1) payload size ] future value) equals: text size
]

{ #category : #tests }
ReferenceFreeValueTest >> testIdentityReferencesAreJudgedAtAnyDepth [
	"A chain whose links each hold a class object — an admissible identity reference — is not
	reference-free: the walk visits it, whatever its length, and it crosses (§1.4: depth is no size).
	A process-owned object below any number of values is found."
	| shallow deep owned |
	shallow := ReferenceFreeLinkFixture chainOf: 10 payload: Object.
	deep := ReferenceFreeLinkFixture chainOf: 1000 payload: Object.
	self deny: (RuntimeDiagnostics isReferenceFree: shallow).
	self assert: [ shallow ] future value == shallow.
	self assert: [ deep ] future value == deep.
	self shouldnt: [ (SharedStorage size: 1 initial: nil) at: 1 put: deep ] raise: BoundaryViolation.
	owned := OrderedCollection new.
	#(3 1000) do: [ :length |
		self
			should: [ (SharedStorage size: 1 initial: nil) at: 1 put: (ReferenceFreeLinkFixture chainOf: length payload: owned) ]
			raise: BoundaryViolation ]
]

{ #category : #tests }
ReferenceFreeValueTest >> testReferenceFreeCompletedValueIsExportedAsItself [
	"#completedValue (§19.3, F-34.3-179) admits a marked value as itself whatever its depth, and one
	with an identity reference that may cross in every link likewise. A reference that may not cross
	makes the export fall back to descriptive delivery with the field omitted (§19.11.6)."
	| var deep var d r payloadLength inadmissible |
	deep := ReferenceFreeLinkFixture chainOf: 1000 payload: 'p'.
	d := FailureDescription of: (ReferenceFreeFailureFixture payload: deep).
	self assert: d isTyped.
	self deny: d isOmitted.
	self assert: (d fieldAt: #payload ifAbsent: [ nil ]) == deep.
	r := d reconstruct.
	self assert: r payload == deep.
	payloadLength := [ [ (ReferenceFreeFailureFixture payload: (ReferenceFreeLinkFixture chainOf: 1000 payload: 9)) signal ] future value ]
		on: ReferenceFreeFailureFixture do: [ :e | e payload length ].
	self assert: payloadLength equals: 1000.
	deep := ReferenceFreeLinkFixture chainOf: 1000 payload: Object.
	d := FailureDescription of: (ReferenceFreeFailureFixture payload: deep).
	self assert: d isTyped.
	self assert: (d fieldAt: #payload ifAbsent: [ nil ]) == deep.
	inadmissible := FailureDescription of: (ReferenceFreeFailureFixture payload: (ReferenceFreeLinkFixture chainOf: 1000 payload: OrderedCollection new)).
	self assert: inadmissible isDescriptive.
	self assert: inadmissible isOmitted
]
