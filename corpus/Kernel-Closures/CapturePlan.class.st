"I am the capture-and-authority plan of one boundary-crossing operation (spec §6.8.6, the
combined interface of §4.21.11; ADR-013): what enters a child or a safe callable beyond its
immutable bindings, passed as the one under: argument of the operation — futureUnder:,
futureTransferTo:under:, Task execute:under:, execute:transferTo:under:, asSafeCallableUnder:,
Generator on:under:; from M4 fork:under: and the parallel collection operations. I am a value
with three Array fields, each empty when its facet is absent:

- snapshotting: the names (Symbols) of the mutable cells (| var x |, ADR-012) whose current
  contents become invocation-private bindings at boundary setup (§6.8.5 snapshot policy,
  §6.9.4); an immutable binding needs no entry, it is imported by copy;
- borrowing: the borrow requests (BorrowRequest, M4);
- allocating: the allocation requests (AllocationRequest, M4).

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
snapshotting:borrowing:allocating: sets the three facets directly (nil for an empty one). A
name that is not a Symbol is InvalidArgument.

Equality. My equality key is the set of my snapshot names (snapshotKey: the distinct names in
ascending order, a String value) and my requests in plan order (requestKey: a chain of
Association values, request -> rest, nil at the end; ADR-018 B.1): plans naming the same cells
are equal whatever the order or repetition of the names, and plans holding equal requests —
BorrowRequests and AllocationRequests are values whose fields are their keys, a descriptor
contributing its identity (§1.4) — are equal and print alike. printOn: lists the elements,
CapturePlan(#counter #total), so a diagnostic can show the plan a child was accepted under
(§31).

I am inert data: creating, composing or holding me reads no protected contents, grants no
borrow, transfers nothing, creates no child and makes no closure shareable (§6.8.6, §4.21.2).
The accepting operation validates me whole before acceptance — every mutable cell named, every
name resolving to exactly one binding (ADR-011 D.1), the captures admissible — and authority is
checked there, against the process applying me. Independent operations (futures, tasks,
generators) and safe callables take snapshot entries only: a plan with a borrow or allocation
request is InvalidCapture before acceptance (asIndependentPlan; §4.21.2, §6.8.7, §6.9.3).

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
	#fields : [ #snapshotting, #borrowing, #allocating, #snapshotKey, #requestKey ],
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
	| names borrows allocations |
	AllocationDomain current isNil ifFalse: [
		^ AllocationDomain select: nil during: [
			self snapshotting: cellNames borrowing: borrowRequests allocating: allocationRequests ] ].
	names := self namesFrom: cellNames.
	borrows := self requestsFrom: borrowRequests.
	allocations := self requestsFrom: allocationRequests.
	^ self basicNew
		setSnapshotting: names
			borrowing: borrows
			allocating: allocations
			key: (self keyOf: names)
			requestKey: (self requestKeyOf: borrows , allocations);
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
	"The one empty Array every empty facet holds: a literal, read-only and identical on every
	call, so that plans without requests have equal equality keys (§1.4: an Array contributes
	its identity)."
	^ #()
]

{ #category : #private }
CapturePlan class >> namesFrom: cellNames [
	"cellNames as a read-only Array of distinct Symbols in first-occurrence order: a read-only
	Array without repetitions is kept, so a literal stays a shareable constant; anything else is
	copied into a read-only Array (Array >> asReadOnlyCopy, ADR-018 F.7); nil is the empty facet.
	InvalidArgument for anything but a collection of Symbols."
	| names distinct |
	cellNames isNil ifTrue: [ ^ self noEntries ].
	cellNames isSymbol ifTrue: [ ^ InvalidArgument signal: 'a capture plan names its cells with an Array of Symbols: write #(', cellNames, ')' ].
	cellNames isCollection ifFalse: [ ^ InvalidArgument signal: 'a capture plan names its cells with an Array of Symbols, not ', cellNames printString ].
	names := cellNames asArray.
	names do: [ :each | each isSymbol ifFalse: [ ^ InvalidArgument signal: 'a capture plan names its cells with Symbols, not ', each printString ] ].
	names isEmpty ifTrue: [ ^ self noEntries ].
	distinct := OrderedCollection new.
	names do: [ :each | (distinct includes: each) ifFalse: [ distinct add: each ] ].
	(distinct size = names size and: [ names isReadOnly ]) ifTrue: [ ^ names ].
	^ distinct asArray asReadOnlyCopy
]

{ #category : #private }
CapturePlan class >> requestsFrom: requests [
	"requests as a read-only Array no other object can change (a read-only Array is kept,
	anything else copied with asReadOnlyCopy, ADR-018 F.7), or the empty facet for nil or an
	empty collection. The elements are validated by the accepting operation
	(asStructuredPlanFor:, ADR-018 B.3)."
	| array |
	requests isNil ifTrue: [ ^ self noEntries ].
	requests isCollection ifFalse: [ ^ InvalidArgument signal: 'a request facet of a capture plan is an Array, not ', requests printString ].
	array := requests asArray.
	array isEmpty ifTrue: [ ^ self noEntries ].
	array isReadOnly ifTrue: [ ^ array ].
	^ array asReadOnlyCopy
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
CapturePlan class >> requestKeyOf: requests [
	"The equality key of the request facets (ADR-018 B.1): the requests in plan order as a chain
	of Association values (request -> rest, nil at the end), so that plans holding equal
	requests are equal; nil for none."
	^ requests reversed inject: nil into: [ :rest :each | Association key: each value: rest ]
]

{ #category : #initialization }
CapturePlan >> setSnapshotting: names borrowing: borrowRequests allocating: allocationRequests key: aString requestKey: aChain [
	snapshotting := names.
	borrowing := borrowRequests.
	allocating := allocationRequests.
	snapshotKey := aString.
	requestKey := aChain
]

{ #category : #accessing }
CapturePlan >> snapshotting [
	"The names of the cells I snapshot: an Array of distinct Symbols in first-occurrence order."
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
	(§4.21.2, §4.21.3). My request key is nil exactly when both request facets are empty
	(requestKeyOf:), so the test reads one field and sends nothing (slice WS-B8.1: the under:
	façades test every plan they take)."
	^ requestKey ~~ nil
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
	"Answer myself for an operation that is not a structured child — an independent future,
	task or generator, or a safe callable — which takes snapshot entries only. A borrow or
	allocation request is InvalidCapture, signalled before acceptance and before any effect:
	allocation leases go to structured children only (§4.21.2), a planned future join does not
	authorize borrowing (§6.8.7), a safe callable rejects borrowed bindings and leases (§6.9.3;
	ADR-013 §3). The test is hasRequests' field read, inline (slice WS-B8.1)."
	requestKey == nil ifTrue: [ ^ self ].
	^ InvalidCapture signal: 'borrow and allocation requests are accepted only by structured operations (TaskScope fork:under:, the parallel collection operations; spec §4.21.2-4.21.3): an independent future, task or generator and a safe callable take snapshot entries only, not ', self printString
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
CapturePlan >> namesABinding: aBorrowingEntry [
	"Whether aBorrowingEntry names a lexical cell rather than storage (ADR-018 B.9): a Symbol, or
	a BorrowRequest whose footprint is a Symbol or an Array holding one."
	| footprint |
	aBorrowingEntry isSymbol ifTrue: [ ^ true ].
	(aBorrowingEntry isKindOf: BorrowRequest) ifFalse: [ ^ false ].
	footprint := aBorrowingEntry footprint.
	footprint isSymbol ifTrue: [ ^ true ].
	^ (footprint isKindOf: Array) and: [ footprint anySatisfy: [ :each | each isSymbol ] ]
]

{ #category : #composing }
CapturePlan >> , aPlanOrElement [
	"A new plan with my elements followed by those of aPlanOrElement (anything that answers
	asCapturePlan): the snapshot names merged, first occurrence kept, and the request facets
	concatenated (ADR-013 §2). Composing reads, grants and creates nothing. The composition is
	made in the process's own region whatever allocation domain is selected, as every plan is
	(snapshotting:borrowing:allocating:)."
	| other |
	AllocationDomain current isNil ifFalse: [ ^ AllocationDomain select: nil during: [ self , aPlanOrElement ] ].
	other := aPlanOrElement asCapturePlan.
	^ self class
		snapshotting: snapshotting , other snapshotting
		borrowing: borrowing , other borrowing
		allocating: allocating , other allocating
]

{ #category : #printing }
CapturePlan >> printOn: aStream [
	"CapturePlan(#counter #total): the snapshot names, then each non-empty request facet after
	its keyword — CapturePlan(#counter borrowing: #(...))."
	aStream nextPutAll: 'CapturePlan('.
	snapshotting do: [ :name | aStream print: name ] separatedBy: [ aStream space ].
	(snapshotting notEmpty and: [ self hasRequests ]) ifTrue: [ aStream space ].
	borrowing isEmpty ifFalse: [ aStream nextPutAll: 'borrowing: '; print: borrowing ].
	(borrowing notEmpty and: [ allocating notEmpty ]) ifTrue: [ aStream space ].
	allocating isEmpty ifFalse: [ aStream nextPutAll: 'allocating: '; print: allocating ].
	aStream nextPut: $)
]
