"I am the capture-and-authority plan of one boundary-crossing operation (spec §6.8.6, the
combined interface of §4.21.11; ADR-013): what enters a child or a safe callable beyond its
immutable bindings, passed as the one under: argument of the operation — futureUnder:,
futureTransferTo:under:, Task execute:under:, execute:transferTo:under:, asSafeCallableUnder:,
Generator on:under:; from M4 fork:under: and the parallel collection operations. I am a value
with three Array facets, each empty when absent, and two for the restarts that a child offers:

- snapshotting: the names (Symbols) of the mutable cells (| var x |, ADR-012) whose current
  contents become invocation-private bindings at boundary setup (§6.8.5 snapshot policy,
  §6.9.4); an immutable binding needs no entry, it is imported by copy;
- borrowing: the borrow requests (BorrowRequest, M4);
- allocating: the allocation requests (AllocationRequest, M4);
- answering: the AnswerPlan that governs the child, or nil (§19.12.6; ADR-041 G);
- supervised: whether the creator answers the child's offers while the child waits (§19.12.8).

Futures, tasks, forks, parallel collections and reductions take an answer plan, and each child they
create is governed by it on its own. A safe callable and a generator create no child of an operation:
InvalidCapture. No operation supervises yet: InvalidCapture, before acceptance.

Construction and composition. The standard form names the cells: [ ... ] futureUnder:
(CapturePlan snapshotting: #(total)) runs under the plan that snapshots total. An Array of
Symbols is the snapshot shorthand and answers the same plan through asCapturePlan: [ ... ]
futureUnder: #(total). A literal array in the under: position is built once (ADR-022 J row 3;
slice WS-B8.1): both compilers compile the plan argument of an under: form written as a literal
array of Symbols to a capture-plan literal, the completed plan the standard form answers held in
the method's literal frame, which the façade's asCapturePlan answers as it is, so no plan is built
at the establishment; the standard form, an Array held in a variable and a literal array anywhere
else are evaluated when they run. A literal array keeps the compile-time resolution of its names
against the capture manifest (ADR-004) and the lint of ADR-012. plan , other answers a new plan
with the snapshot names merged, first occurrence kept (a repeated name is the compatible repeated
policy of §6.8.6), and the requests concatenated; other is anything that answers asCapturePlan. An
Array on the left of , is the Array's own concatenation, so a composition starts from a plan
(#(a) asCapturePlan , other). CapturePlan build: [ :plan | plan snapshot: #total ] is the
cascade form over a CapturePlanBuilder; the two forms answer equal plans.
snapshotting:borrowing:allocating: sets the three Array facets directly (nil for an empty one),
snapshotting:borrowing:allocating:answering:supervised: all five. A name that is not a Symbol is
InvalidArgument.

Equality. My equality key is the set of my snapshot names (snapshotKey: the distinct names in
ascending order, a String value) and my requests in plan order (requestKey: a chain of
Association values, request -> rest, nil at the end; ADR-018 B.1; before them the answer plan, by its
identity, and the mark of supervision): plans naming the same cells
are equal whatever the order or repetition of the names, and plans holding equal requests —
BorrowRequests and AllocationRequests are values whose fields are their keys, a descriptor
contributing its identity (§1.4) — are equal and print alike. printOn: lists the elements,
CapturePlan(#counter #total), so a diagnostic can show the plan a child was accepted under
(§31).

I am inert data: creating, composing or holding me reads no protected contents, grants no
borrow, transfers nothing, creates no child and makes no closure shareable (§6.8.6, §4.21.2).
The accepting operation validates me whole before acceptance — every mutable cell named, every
name resolving to exactly one binding (ADR-011 D.1), the captures and the arguments of the answer
plan admissible — and authority is
checked there, against the process applying me. Independent operations (futures, tasks,
generators) and safe callables take no borrow or allocation request: InvalidCapture before
acceptance (asIndependentPlan; §4.21.2, §6.8.7, §6.9.3).

Shareability follows the elements (ADR-013 §3). My facets are read-only Arrays — a literal kept
as it is, any other collection copied with Array >> asReadOnlyCopy (ADR-018 F.7, answering
ADR-013's open question 4) —, so a plan of snapshot names, composed or built, is deeply
shareable, a constant; a plan holding requests crosses only where its requests may (a request
from a lease holds a holder-bound handle: never).

Plans under a selected allocation domain (WS-C5; the integrator's decision on WS-F3.6's question
3). I am made in the creating process's own region whatever allocation domain is selected — by
snapshotting:borrowing:allocating:, by , and by build: —, as BorrowRequests and
AllocationRequests are: a plan is the runtime's input to its operation, never data of a lease's
destination. So a builder that allocates under its lease composes its descendants' plans there
(§4.22.11, §4.23.9): (BorrowRequest exclusiveEach: ranges) , (AllocationRequest fromLease:
growth named: #growth). A container the program allocates itself is another matter: a brace
Array or a collection made inside allocateDuring: is fresh storage of the destination, and a
request stored into it is validated for the destination (ADR-018 B.4 step 5) — a request from a
lease, or one over an Array the issuer owns, is refused at that very store with a
BoundaryViolation that says to assemble the plan outside the lease selection. No later step
could admit it soundly — the destination's graph may not hold a holder-bound lease handle or the
issuer's private storage (§4.21.7) —, so the refusal stands and the plan is composed with , or
build: instead."
Class {
	#name : #CapturePlan,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #snapshotting, #borrowing, #allocating, #snapshotKey, #requestKey, #answering, #supervised ],
	#equalityKey : [ #snapshotKey, #requestKey ],
	#category : 'Kernel-Closures'
}

{ #category : #'instance creation' }
CapturePlan class >> snapshotting: cellNames [
	"The plan that snapshots the mutable cells named in cellNames (an Array of Symbols, or nil
	for none) and requests nothing else; cellNames asCapturePlan is the same plan. Repeated
	names merge; a name that is not a Symbol is InvalidArgument."
	^ self snapshotting: cellNames borrowing: nil allocating: nil
]

{ #category : #'instance creation' }
CapturePlan class >> snapshotting: cellNames borrowing: borrowRequests allocating: allocationRequests [
	"The plan with its three facets given directly, each an Array (any collection is copied
	into a read-only one) or nil for an empty facet. The request facets hold BorrowRequests and
	AllocationRequests (M4); no independent operation accepts a plan that has any
	(InvalidCapture before acceptance, asIndependentPlan). The plan is made in the current
	process's own region whatever allocation domain is selected (ADR-018 C.2; WS-C5), as its
	requests are: a plan is the runtime's input to its operation, never storage of a lease's
	destination, so a builder composes its descendants' plans while it allocates under its lease
	(spec §4.22.11, §4.23.9)."
	^ self snapshotting: cellNames borrowing: borrowRequests allocating: allocationRequests answering: nil supervised: false
]

{ #category : #'instance creation' }
CapturePlan class >> answering: anAnswerPlan [
	"The plan that governs a child by anAnswerPlan and requests nothing else (§19.12.6).
	InvalidArgument for anything but an AnswerPlan."
	^ self snapshotting: nil borrowing: nil allocating: nil answering: (AnswerPlan checked: anAnswerPlan) supervised: false
]

{ #category : #'instance creation' }
CapturePlan class >> supervised [
	"The plan under which the creator answers the offers of a child (§19.12.8), and which requests
	nothing else."
	^ self snapshotting: nil borrowing: nil allocating: nil answering: nil supervised: true
]

{ #category : #'instance creation' }
CapturePlan class >> snapshotting: cellNames borrowing: borrowRequests allocating: allocationRequests answering: anAnswerPlan supervised: aBoolean [
	"The plan with all its facets: the Array facets as snapshotting:borrowing:allocating: takes them,
	an AnswerPlan or nil, and a Boolean."
	| names borrows allocations |
	AllocationDomain current isNil ifFalse: [
		^ AllocationDomain select: nil during: [
			self snapshotting: cellNames borrowing: borrowRequests allocating: allocationRequests answering: anAnswerPlan supervised: aBoolean ] ].
	anAnswerPlan isNil ifFalse: [ AnswerPlan checked: anAnswerPlan ].
	(aBoolean == true or: [ aBoolean == false ]) ifFalse: [
		^ InvalidArgument signal: 'whether a capture plan supervises is a Boolean, not ', aBoolean printString ].
	names := self namesFrom: cellNames.
	borrows := self requestsFrom: borrowRequests.
	allocations := self requestsFrom: allocationRequests.
	^ self basicNew
		setSnapshotting: names
			borrowing: borrows
			allocating: allocations
			answering: anAnswerPlan
			supervised: aBoolean
			key: (self keyOf: names)
			requestKey: (self requestKeyOf: borrows , allocations answering: anAnswerPlan supervised: aBoolean);
		complete
]

{ #category : #'instance creation' }
CapturePlan class >> build: aBlock [
	"The cascade form (ADR-013 §2): evaluate aBlock with a fresh CapturePlanBuilder and answer
	the plan it describes — CapturePlan build: [ :plan | plan snapshot: #counter; snapshot:
	#total ] equals #(counter total) asCapturePlan. The builder is owned by the current process
	and used only inside aBlock: build: closes it. The builder and what it collects are made in
	the process's own region whatever allocation domain is selected, as the plan is; aBlock
	itself runs in the caller's domain."
	| builder |
	builder := AllocationDomain current isNil
		ifTrue: [ CapturePlanBuilder new ]
		ifFalse: [ AllocationDomain select: nil during: [ CapturePlanBuilder new ] ].
	aBlock value: builder.
	^ builder plan
]

{ #category : #private }
CapturePlan class >> noEntries [
	"The array every empty facet holds: a literal, the same value wherever it is written (§1.11)."
	^ #()
]

{ #category : #private }
CapturePlan class >> namesFrom: cellNames [
	"cellNames as a LiteralArray of distinct Symbols in first-occurrence order (ADR-042 D): a
	literal without repetitions is kept as it is; nil is the empty facet. InvalidArgument for
	anything but a collection of Symbols."
	| distinct |
	cellNames isNil ifTrue: [ ^ self noEntries ].
	cellNames isSymbol ifTrue: [ ^ InvalidArgument signal: 'a capture plan names its cells with an Array of Symbols: write #(', cellNames, ')' ].
	cellNames isCollection ifFalse: [ ^ InvalidArgument signal: 'a capture plan names its cells with an Array of Symbols, not ', cellNames printString ].
	cellNames do: [ :each | each isSymbol ifFalse: [ ^ InvalidArgument signal: 'a capture plan names its cells with Symbols, not ', each printString ] ].
	cellNames isEmpty ifTrue: [ ^ self noEntries ].
	distinct := OrderedCollection new.
	cellNames do: [ :each | (distinct includes: each) ifFalse: [ distinct add: each ] ].
	(distinct size = cellNames size and: [ cellNames isKindOf: LiteralArray ]) ifTrue: [ ^ cellNames ].
	^ distinct asLiteralArray
]

{ #category : #private }
CapturePlan class >> requestsFrom: requests [
	"requests as an array no other object can change (a literal or a read-only Array is kept,
	anything else copied with asReadOnlyCopy, ADR-018 F.7), or the empty facet for nil or an
	empty collection. The elements are validated by the accepting operation
	(asStructuredPlanFor:, ADR-018 B.3)."
	requests isNil ifTrue: [ ^ self noEntries ].
	requests isCollection ifFalse: [ ^ InvalidArgument signal: 'a request facet of a capture plan is an Array, not ', requests printString ].
	requests isEmpty ifTrue: [ ^ self noEntries ].
	(requests isArray and: [ requests isReadOnly ]) ifTrue: [ ^ requests ].
	^ requests asArray asReadOnlyCopy
]

{ #category : #private }
CapturePlan class >> keyOf: names [
	"The equality key of a snapshot facet: its distinct names in ascending order separated by
	spaces, a String value — equal for equal sets of names, whatever their order."
	| builder |
	names isEmpty ifTrue: [ ^ '' ].
	builder := StringBuilder new.
	(names sorted: [ :a :b | a <= b ]) do: [ :each | builder nextPutAll: each ] separatedBy: [ builder space ].
	^ builder contents
]

{ #category : #private }
CapturePlan class >> requestKeyOf: requests answering: anAnswerPlan supervised: aBoolean [
	"The equality key of all facets but the first (ADR-018 B.1): the requests in plan order as a chain
	of Association values (request -> rest, nil at the end), so that plans holding equal
	requests are equal; before them the answer plan and the mark of supervision, where there are any.
	nil exactly when the plan has snapshot names only."
	| requested answered |
	requested := requests reversed inject: nil into: [ :rest :each | Association key: each value: rest ].
	answered := anAnswerPlan isNil ifTrue: [ requested ] ifFalse: [ Association key: anAnswerPlan value: requested ].
	^ aBoolean ifTrue: [ Association key: #supervised value: answered ] ifFalse: [ answered ]
]

{ #category : #initialization }
CapturePlan >> setSnapshotting: names borrowing: borrowRequests allocating: allocationRequests answering: anAnswerPlan supervised: aBoolean key: aString requestKey: aChain [
	snapshotting := names.
	borrowing := borrowRequests.
	allocating := allocationRequests.
	answering := anAnswerPlan.
	supervised := aBoolean.
	snapshotKey := aString.
	requestKey := aChain
]

{ #category : #accessing }
CapturePlan >> snapshotting [
	"The names of the cells I snapshot: a LiteralArray of distinct Symbols in first-occurrence
	order."
	^ self exposed: snapshotting
]

{ #category : #accessing }
CapturePlan >> borrowing [
	"My borrow requests (M4), an Array, empty in every plan an M2 operation accepts."
	^ self exposed: borrowing
]

{ #category : #accessing }
CapturePlan >> allocating [
	"My allocation requests (M4), an Array, empty in every plan an M2 operation accepts."
	^ self exposed: allocating
]

{ #category : #accessing }
CapturePlan >> answering [
	"The AnswerPlan that governs the child (§19.12.6), or nil."
	^ answering
]

{ #category : #private }
CapturePlan >> exposed: anArray [
	"anArray itself when it is read-only — every facet is since WS-C5 (ADR-018 F.7) —,
	otherwise a copy: no caller may change a plan's facet under it."
	^ anArray isReadOnly ifTrue: [ anArray ] ifFalse: [ anArray copy ]
]

{ #category : #testing }
CapturePlan >> isEmpty [
	"Whether I request nothing: the operation's plain form then does the same (futureUnder: #()
	is future)."
	^ snapshotting isEmpty and: [ requestKey == nil ]
]

{ #category : #testing }
CapturePlan >> hasRequests [
	"Whether I hold borrow or allocation requests, which only structured operations accept
	(§4.21.2, §4.21.3)."
	^ borrowing notEmpty or: [ allocating notEmpty ]
]

{ #category : #testing }
CapturePlan >> isSupervised [
	"Whether the creator answers the child's offers while the child waits (§19.12.8)."
	^ supervised
]

{ #category : #converting }
CapturePlan >> asCapturePlan [
	"I am a plan: the under: façades take me as I am (ADR-013 §2), a capture-plan literal
	included — the plan a literal under: argument compiles to (ADR-022 J row 3) —, so they skip
	the construction Array >> asCapturePlan runs."
	^ self
]

{ #category : #converting }
CapturePlan >> asIndependentPlan [
	"Answer myself for an operation that is not a structured child — an independent future or
	task, or, by asCallablePlan, a generator or a safe callable. A borrow or
	allocation request is InvalidCapture, signalled before acceptance and before any effect:
	allocation leases go to structured children only (§4.21.2), a planned future join does not
	authorize borrowing (§6.8.7), a safe callable rejects borrowed bindings and leases (§6.9.3;
	ADR-013 §3). My request key is nil exactly when I have snapshot names only, so that a plan of
	names costs one read of a field here (slice WS-B8.1)."
	requestKey == nil ifTrue: [ ^ self ].
	self hasRequests ifFalse: [ ^ self withoutSupervision ].
	^ InvalidCapture signal: 'borrow and allocation requests are accepted only by structured operations (TaskScope fork:under:, the parallel collection operations; spec §4.21.2-4.21.3): an independent future, task or generator and a safe callable take none, not ', self printString
]

{ #category : #converting }
CapturePlan >> asCallablePlan [
	"Answer myself for a safe callable, a generator's included, which takes snapshot entries only: as
	asIndependentPlan, and InvalidCapture for an answer plan too, which governs the child of an operation
	(§19.12.6; ADR-041 G)."
	self asIndependentPlan.
	answering isNil ifTrue: [ ^ self ].
	^ InvalidCapture signal: 'an answer plan governs the child of an operation, and a safe callable and a generator are none (spec §19.12.6): not ', self printString
]

{ #category : #converting }
CapturePlan >> asStructuredPlanFor: anOperation [
	"Answer myself for a structured operation (ADR-018 B.1, B.7) — #fork (fork:under:), #forkAll
	(forkAll:under:) or #collection (a parallel collection or reduction) — after checking that
	it takes my borrow requests' assignments: exclusiveEach: lends one footprint per child, so a
	single fork refuses it; sequential: lends in input order, so only a collection takes it, and
	at most once. InvalidArgument otherwise, before any effect. A borrowing entry that names a
	lexical cell — a Symbol, or a request whose footprint is one — is InvalidCapture: borrowed
	bindings are an extension of §6.8.5 that ManyTalk does not provide (B.9); the state to lend
	lives in an object of a registered region, borrowed through its footprint, and the cell itself
	is snapshotted. The runtime validates the rest at the operation's compound
	acceptance: footprints, authority, overlaps, live grants, the number of footprints of an
	exclusiveEach: (B.3). A plan of snapshot names only — no request, so none of the checks
	below can refuse it — is answered after the operation's check (slice WS-B8.1: the structured
	façades take every literal plan this way)."
	| sequentials leases |
	(anOperation == #fork or: [ anOperation == #forkAll or: [ anOperation == #collection ] ]) ifFalse: [
		^ InvalidArgument signal: 'a structured operation is #fork, #forkAll or #collection, not ', anOperation printString ].
	requestKey == nil ifTrue: [ ^ self ].
	self withoutSupervision.
	borrowing do: [ :each |
		(self namesABinding: each) ifTrue: [
			^ InvalidCapture signal: 'borrowed bindings of lexical cells are an extension ManyTalk does not provide (spec §6.8.5, ADR-018 B.9): hold the state in an object of a registered region and borrow its footprint, or snapshot the cell; not ', each printString ].
		(each isKindOf: BorrowRequest) ifFalse: [
			^ InvalidArgument signal: 'a plan borrows with BorrowRequests, not ', each printString ] ].
	(anOperation == #fork and: [ borrowing anySatisfy: [ :each | each assignment == #each ] ]) ifTrue: [
		^ InvalidArgument signal: 'exclusiveEach: lends one footprint per child: use forkAll:under: or a parallel collection' ].
	sequentials := borrowing select: [ :each | each assignment == #sequential ].
	(anOperation ~~ #collection and: [ sequentials notEmpty ]) ifTrue: [
		^ InvalidArgument signal: 'sequential: lends to the invocations of a parallel collection or reduction in input order' ].
	sequentials size > 1 ifTrue: [ ^ InvalidArgument signal: 'a plan lends sequentially at most once' ].
	"Its allocation requests (ADR-018 C.1, A9.2; WS-A8): AllocationRequests, under names unique in
	the plan, since a child finds its leases by name (ChildAuthority >> allocationNamed:), and
	AllocationRequest private at most once."
	allocating do: [ :each |
		(each isKindOf: AllocationRequest) ifFalse: [
			^ InvalidArgument signal: 'a plan allocates with AllocationRequests, not ', each printString ] ].
	leases := allocating reject: [ :each | each isPrivate ].
	allocating size - leases size > 1 ifTrue: [
		^ InvalidArgument signal: 'a plan names AllocationRequest private at most once (§4.21.2)' ].
	(leases collect: [ :each | each name ]) asSet size = leases size ifFalse: [
		^ InvalidArgument signal: 'the allocation requests of a plan have distinct names (ADR-018 C.1)' ].
	^ self
]

{ #category : #private }
CapturePlan >> withoutSupervision [
	"Myself, or InvalidCapture for a plan that supervises: no operation does yet (ADR-041 G)."
	supervised ifFalse: [ ^ self ].
	^ InvalidCapture signal: 'no operation supervises a child yet (spec §19.12.8): not ', self printString
]

{ #category : #private }
CapturePlan >> namesABinding: aBorrowingEntry [
	"Whether aBorrowingEntry names a lexical cell rather than storage (ADR-018 B.9): a Symbol, or
	a BorrowRequest whose footprint is a Symbol or an Array holding one."
	| footprint |
	aBorrowingEntry isSymbol ifTrue: [ ^ true ].
	(aBorrowingEntry isKindOf: BorrowRequest) ifFalse: [ ^ false ].
	footprint := aBorrowingEntry footprint.
	footprint isSymbol ifTrue: [ ^ true ].
	^ footprint isArray and: [ footprint anySatisfy: [ :each | each isSymbol ] ]
]

{ #category : #composing }
CapturePlan >> , aPlanOrElement [
	"A new plan with my elements followed by those of aPlanOrElement (anything that answers
	asCapturePlan): the snapshot names merged, first occurrence kept, the request facets concatenated,
	and so the answer plans (ADR-013 §2, ADR-041 G); it supervises when either does. Composing reads, grants and creates nothing. The composition is
	made in the process's own region whatever allocation domain is selected, as every plan is
	(snapshotting:borrowing:allocating:)."
	| other |
	AllocationDomain current isNil ifFalse: [ ^ AllocationDomain select: nil during: [ self , aPlanOrElement ] ].
	other := aPlanOrElement asCapturePlan.
	^ self class
		snapshotting: snapshotting , other snapshotting
		borrowing: borrowing , other borrowing
		allocating: allocating , other allocating
		answering: (self answeringWith: other answering)
		supervised: (supervised or: [ other isSupervised ])
]

{ #category : #private }
CapturePlan >> answeringWith: anAnswerPlan [
	"My answer plan followed by anAnswerPlan; either may be nil."
	answering isNil ifTrue: [ ^ anAnswerPlan ].
	^ anAnswerPlan isNil ifTrue: [ answering ] ifFalse: [ answering , anAnswerPlan ]
]

{ #category : #printing }
CapturePlan >> printOn: aStream [
	"CapturePlan(#counter #total): the snapshot names, then every other facet that is there after
	its keyword — CapturePlan(#counter borrowing: #(...))."
	| parts |
	parts := OrderedCollection new.
	snapshotting do: [ :name | parts add: name printString ].
	borrowing isEmpty ifFalse: [ parts add: 'borrowing: ' , borrowing printString ].
	allocating isEmpty ifFalse: [ parts add: 'allocating: ' , allocating printString ].
	answering isNil ifFalse: [ parts add: 'answering: ' , answering printString ].
	supervised ifTrue: [ parts add: 'supervised' ].
	aStream nextPutAll: 'CapturePlan('.
	parts do: [ :each | aStream nextPutAll: each ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]
