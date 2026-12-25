"§25.2's operand coverage (spec §25.2: 'receivers, arguments, identity comparisons, primitive
operands, collection elements, and reflection'; 'receiver interception alone is insufficient';
ADR-022 D.3, F.6, K.3): one test per kind of operand a deferred reference may meet — a receiver,
an argument, a primitive operand, ==, = and ~=, identityHash, a store into an instance variable, an
outer-temporary store, a block capture, a return, a non-local return, thisContext, printOn:, a
conditional jump and, since slice WS-K90, == nil and an inlined ifNil:ifNotNil:. Each runs a class-side body in a task named for its role (Level0Case >>
run:as:): between its two notes the body issues a pure send, whose result is a deferred reference,
and uses that result in the operation of its kind. Each test asserts that the region's passes show
the attempt issued and then resolved (#level0Issued before #level0Resolving, the resolution an
acceptance or a drop) and that the operation saw the resolved value where it stands — its answer
is the one the reference execution gives, which a deferred reference in that place could not give
(an == of a deferred reference with the value is false, a conditional jump on one is a non-boolean,
a deferred word in a heap slot is refused by the heap). These are the stage-7 gate's checks beside
the matrix (K.3), no rows. Written by WS-D8.1 as skeletons with their assertions sketched; each
skips until WS-L1.1 has merged (the Level0 mode's resolution at every operand, D.3), and WS-D8.2
completes them."
Class {
	#name : #Level0OperandTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
Level0OperandTest class >> receiverAs: aRole [
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	answer := sum negated.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> argumentAs: aRole [
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	answer := 1 max: sum.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> primitiveOperandAs: aRole [
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	answer := 1 + sum.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> nilIdentityAs: aRole [
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	answer := sum == nil.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> inlinedNilTestAs: aRole [
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	answer := sum ifNil: [ 0 ] ifNotNil: [ :value | value + 1 ].
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> identityAs: aRole [
	| ending sum answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	answer := sum == 5050.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> equalityAs: aRole [
	"= and ~= on either side of a deferred value, and ~= between a deferred identity result and an
	equal Array, which the Array's own = decides."
	| ending sum other digits answer |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	answer := sum ~= 5051 and: [ sum = 5050 ].
	other := Level0Fixture sumTo: 101.
	digits := Level0Fixture digitsOf: 5050.
	self end: ending.
	^ answer and: [ 5151 = other and: [ (digits ~= { 5. 0. 5. 0 }) not and: [ digits ~= 5050 ] ] ]
]

{ #category : #bodies }
Level0OperandTest class >> identityHashAs: aRole [
	| ending digits hash answer |
	ending := self begin: aRole.
	digits := Level0Fixture digitsOf: 5050.
	hash := digits identityHash.
	self end: ending.
	answer := hash = digits identityHash and: [ digits = #(5 0 5 0) asArray ].
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> storeAs: aRole [
	| ending fixture answer |
	fixture := Level0Fixture datum: 0.
	ending := self begin: aRole.
	answer := fixture storeSumOf: 100.
	self end: ending.
	^ answer = fixture datum
]

{ #category : #bodies }
Level0OperandTest class >> outerTemporaryStoreAs: aRole [
	| ending var total |
	total := 0.
	ending := self begin: aRole.
	[ :n |
		| sum |
		sum := Level0Fixture sumTo: n.
		total := sum ] value: 100.
	self end: ending.
	^ total
]

{ #category : #bodies }
Level0OperandTest class >> blockCaptureAs: aRole [
	| ending sum block |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	block := [ sum + 1 ].
	self end: ending.
	^ block value
]

{ #category : #bodies }
Level0OperandTest class >> returnAs: aRole [
	| ending answer |
	ending := self begin: aRole.
	answer := self sumReturnedBy: 100.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> sumReturnedBy: anInteger [
	"The issuing frame's return of a deferred reference: the return resolves first (ADR-022 D.5)."
	^ Level0Fixture sumTo: anInteger
]

{ #category : #bodies }
Level0OperandTest class >> nonLocalReturnAs: aRole [
	| ending answer |
	ending := self begin: aRole.
	answer := self sumByNonLocalReturn: 100.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> sumByNonLocalReturn: anInteger [
	"A block frame issues the send and returns its deferred result out of itself to this method's
	sender — a non-local return out of the issuing frame, which resolves first (ADR-022 D.3, D.5)."
	[ :n |
		| sum |
		sum := Level0Fixture sumTo: n.
		^ sum ] value: anInteger.
	^ 0
]

{ #category : #bodies }
Level0OperandTest class >> thisContextAs: aRole [
	"thisContext materialises the activation: a barrier, which resolves first, so the context's
	temporary 2 — sum, after the argument aRole — holds the value, never a deferred reference
	(ADR-022 D.3, E.1 row 8)."
	| sum context answer ending |
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	context := thisContext.
	answer := context tempAt: 2.
	self end: ending.
	^ answer
]

{ #category : #bodies }
Level0OperandTest class >> printOnAs: aRole [
	| ending sum builder |
	builder := StringBuilder new.
	ending := self begin: aRole.
	sum := Level0Fixture sumTo: 100.
	sum printOn: builder.
	self end: ending.
	^ builder contents
]

{ #category : #bodies }
Level0OperandTest class >> conditionalJumpAs: aRole [
	| ending even answer |
	ending := self begin: aRole.
	even := Level0Fixture sumIsEven: 100.
	answer := even ifTrue: [ #even ] ifFalse: [ #odd ].
	self end: ending.
	^ answer
]

{ #category : #running }
Level0OperandTest >> resolvedAnswerOf: aSelector as: aRole [
	"Run the body aSelector as aRole, assert that its region issued an attempt and resolved it, and
	answer the body's answer. Under the predictor (H.2) sumTo: and digitsOf: are admitted by their
	loops, while the one-send helpers sumReturnedBy: and sumByNonLocalReturn: are not, so the frame
	whose return a test exercises is the one that issued the attempt."
	| answer |
	self requireLevelZero.
	self forgetPredictions.
	answer := self run: aSelector as: aRole.
	self assertResolvedIn: (self passesOf: aRole).
	^ answer
]

{ #category : #tests }
Level0OperandTest >> testAReceiverIsResolvedBeforeTheSend [
	"§25.2 'receivers' (ADR-022 D.3): a send to a deferred reference observes it — a send to one is
	never a dispatch — so sum negated answers -5050."
	self assert: -5050 equals: (self resolvedAnswerOf: #receiverAs: as: 'operand01')
]

{ #category : #tests }
Level0OperandTest >> testAnArgumentIsResolvedBeforeTheSend [
	"§25.2 'arguments' (ADR-022 D.3, C.1 item 2: a deferred operand is observed first): 1 max: sum
	answers 5050."
	self assert: 5050 equals: (self resolvedAnswerOf: #argumentAs: as: 'operand02')
]

{ #category : #tests }
Level0OperandTest >> testAPrimitiveOperandIsResolvedBeforeThePrimitive [
	"§25.2 'primitive operands' (ADR-022 D.3: a special selector's fast path refuses a deferred
	operand, its slow path resolves): 1 + sum answers 5051."
	self assert: 5051 equals: (self resolvedAnswerOf: #primitiveOperandAs: as: 'operand03')
]

{ #category : #tests }
Level0OperandTest >> testAnIdentityComparisonIsResolvedFirst [
	"§25.2 'identity comparisons' (ADR-022 D.3): sum == 5050 compares the value, not the deferred
	word, and answers true."
	self assert: (self resolvedAnswerOf: #identityAs: as: 'operand04')
]

{ #category : #tests }
Level0OperandTest >> testAnEqualityIsResolvedFirst [
	"§25.2 'identity comparisons', §1.7.4: the runtime decides = and ~= by the branches of the
	values compared, never by a deferred word, which has none."
	self assert: (self resolvedAnswerOf: #equalityAs: as: 'operand16')
]

{ #category : #tests }
Level0OperandTest >> testANilIdentityTestIsResolvedFirst [
	"Slice WS-K90: sum == nil, the test an inlined ifNil: makes, takes the slow path for a deferred
	operand — the special selector's fast path takes equal words, two immediates and, since slice
	WS-K93 (D190), nil against an immediate or a reference, never a deferred word — so the slow
	path resolves it and answers false."
	self deny: (self resolvedAnswerOf: #nilIdentityAs: as: 'operand14')
]

{ #category : #tests }
Level0OperandTest >> testAnInlinedNilTestIsResolvedFirst [
	"Slice WS-K90 (ADR-004's amendment): sum ifNil: [ 0 ] ifNotNil: [ :value | value + 1 ], inlined
	as an identity test with nil, tests the value, binds it and answers 5051."
	self assert: 5051 equals: (self resolvedAnswerOf: #inlinedNilTestAs: as: 'operand15')
]

{ #category : #tests }
Level0OperandTest >> testAnIdentityHashIsTheResultsOwn [
	"§25.2, §2.2 (ADR-022 D.3, D.4): the identityHash of a deferred identity result is its object's
	— the hash observed before the region's end equals the object's afterwards, and the object is
	the attempt's result, forwarded, never a replacement."
	self assert: (self resolvedAnswerOf: #identityHashAs: as: 'operand05')
]

{ #category : #tests }
Level0OperandTest >> testAStoreIntoAnInstanceVariableIsResolvedFirst [
	"ADR-022 D.2, D.3, E.1 row 10: no deferred reference reaches a heap slot; the store resolves
	the value first, and the field holds 5050."
	self assert: (self resolvedAnswerOf: #storeAs: as: 'operand06')
]

{ #category : #tests }
Level0OperandTest >> testAnOuterTemporaryStoreIsResolvedFirst [
	"ADR-022 D.2, D.3, E.1 row 10: a block frame's store of a deferred result into an outer var
	cell resolves first; the cell holds 5050."
	self assert: 5050 equals: (self resolvedAnswerOf: #outerTemporaryStoreAs: as: 'operand07')
]

{ #category : #tests }
Level0OperandTest >> testABlockCaptureIsResolvedBeforeTheBlockExists [
	"§25.2, ADR-022 D.3, E.1 row 11: a block whose copied values include a deferred reference
	resolves them before it exists (a block may be stored or escape); the block answers 5051."
	self assert: 5051 equals: (self resolvedAnswerOf: #blockCaptureAs: as: 'operand08')
]

{ #category : #tests }
Level0OperandTest >> testAReturnIsResolvedFirst [
	"ADR-022 D.5: the issuing frame's return resolves its live attempts first, so a deferred
	reference never outlives its frame; the caller receives 5050."
	self assert: 5050 equals: (self resolvedAnswerOf: #returnAs: as: 'operand09')
]

{ #category : #tests }
Level0OperandTest >> testANonLocalReturnIsResolvedFirst [
	"ADR-022 D.3, D.5: a non-local return out of the issuing frame resolves first; the method
	answers 5050."
	self assert: 5050 equals: (self resolvedAnswerOf: #nonLocalReturnAs: as: 'operand10')
]

{ #category : #tests }
Level0OperandTest >> testThisContextHoldsNoDeferredReference [
	"§25.2 'reflection', §28.1 (ADR-022 D.3, E.1 row 8): thisContext is a barrier; the
	materialised context's temporary holds 5050."
	self assert: 5050 equals: (self resolvedAnswerOf: #thisContextAs: as: 'operand11')
]

{ #category : #tests }
Level0OperandTest >> testPrintOnPrintsTheResolvedValue [
	"§25.2 'reflection' (ADR-022 D.3): printOn: of a deferred result prints the value, '5050'."
	self assert: '5050' equals: (self resolvedAnswerOf: #printOnAs: as: 'operand12')
]

{ #category : #tests }
Level0OperandTest >> testAConditionalJumpIsResolvedFirst [
	"ADR-022 D.3: a conditional jump on a deferred Boolean observes it — the exec arm tests the
	tag beside its true and false tests — and takes the branch the value chooses, #even."
	self assert: #even equals: (self resolvedAnswerOf: #conditionalJumpAs: as: 'operand13')
]
