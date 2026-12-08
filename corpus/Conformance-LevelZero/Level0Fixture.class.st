"The fixture of Conformance-LevelZero (ADR-022 B.2, B.3, C.1, F.3, F.5): pure methods, which a
speculative attempt may run whole, and an identity object with one field, datum, which the
continuation reads and writes and a helper may not (B.2: owned mutable storage is out, a guard).

Every pure method's own code stores into no managed location, reads no thisContext and declares
no primitive (B.3: MAY_SPECULATE) and has a loop or several sends, the cost hint by which the
predictor first admits a method (H.2). Class side — a class receiver, admitted (C.1):

- sumTo: anInteger, 1 + … + anInteger by a loop;
- hashedStructuresOf: anInteger, F-34.3-191's computation: anInteger fresh identity keys
  (one-element Arrays), an IdentitySet and an IdentityDictionary keyed by them, whose buckets the
  keys' identity hashes choose (§2.4), and the hashes observed while building them, answered as
  { keys. set. dictionary. hashes };
- hashedStructuresOf:readingDatumOf:noting:, the same, then a read of an ordinary object's datum —
  a guard inside an attempt — and a note, which only an inline run reaches (F-34.3-191's dropped
  leg), answered as { keys. set. dictionary. hashes. datum };
- versionedAnswer, { #old. 5050 } by a loop: the method F-34.3-191's code-change leg replaces
  while an attempt of it is held (LevelZeroHashTest restores it afterwards);
- firstOf: anArray, the first element of its argument through a send (F-34.3-192's lent operand);
- digitsOf: anInteger, the decimal digits of anInteger as an Array, by a loop (the operand tests'
  identity result), and sumIsEven:, a Boolean by sumTo:'s loop (the conditional jump's);
- sumTo:thenDatumOf: aFixture, sumTo: and then aFixture's datum — no candidate under H.2's cost
  hint (three sends, no loop), so it runs inline; the guarded candidate of the same name, every
  attempt of it a guard's drop after its loop, is Level0Kernels' (the thrashing workloads');
- libraryHotPathsOf: anInteger, slice WS-L1c's hot paths by a loop — String >> , through the
  builder's primitives, SortedCollection >> add: and Bag >> add: on objects of its own —, answered
  as { text size. sorted residues. occurrences } (Level0LibraryTest);
- slowPure: anInteger, anInteger itself after a loop of its own over 2000: the callee of broader
  Level 0's tests (ADR-028 D.7's Level0Fixture slowPure: 1), whose attempt runs long enough for
  its segment to run on beside it and answers a value the test can predict.

Instance side: datum and datum:, the field; sumTo: on an ordinary receiver whose own code never
reads the receiver's slots (NO_RECEIVER_READ, C.1: admitted with an ordinary receiver);
storeSumOf:, a pure send's deferred result stored into the field (the operand test of a store);
and the behaviour of Level0BarrierTest's actor, whose turn sum: issues a pure send and answers
the field without observing it."
Class {
	#name : #Level0Fixture,
	#superclass : #IdentityObject,
	#instVars : [ 'datum' ],
	#category : 'Conformance-LevelZero'
}

{ #category : #'instance creation' }
Level0Fixture class >> datum: anObject [
	"A fixture whose field holds anObject: an ordinary object, owned by the process that creates it."
	^ self new datum: anObject
]

{ #category : #pure }
Level0Fixture class >> sumTo: anInteger [
	"1 + 2 + … + anInteger by a loop: a pure method, a candidate send (ADR-022 B.3)."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum
]

{ #category : #guards }
Level0Fixture class >> sumTo: anInteger thenCopyOfValueOf: anAssociation noting: aSymbol [
	"sumTo:'s loop, its own, then a copy of anAssociation's value and a note aSymbol, which only an
	inline run reaches: { sum. copy }. An attempt admits no shared argument (ADR-022 C.1 item 2: a
	region-0 or shared object is refused), but an Association is a value and may hold one: when its
	value is a shared region's collection, copy asks basicIsShared, whose primitive has no
	speculative column — a guard inside an attempt (B.2) —, so the attempt is dropped and the send
	runs again inline, where the copy is made inside its transaction (Level0SharedCopyTest; slice
	WS-K72, D178)."
	| var sum copy |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	copy := anAssociation value copy.
	Checkpoint reach: aSymbol.
	^ Array with: sum with: copy
]

{ #category : #pure }
Level0Fixture class >> libraryHotPathsOf: anInteger [
	"Slice WS-L1c's hot paths inside an attempt: anInteger rounds of String >> , through the
	builder's primitives (WS-K68), SortedCollection >> add:'s binary search and insertion, and
	Bag >> add:'s count, every object the attempt's own: { the text's size. the sorted residues.
	how often 1 occurs among the residues modulo 3 }."
	| var text sorted bag |
	text := ''.
	sorted := SortedCollection new.
	bag := Bag new.
	1 to: anInteger do: [ :i |
		text := text , 'ab'.
		sorted add: i \\ 7.
		bag add: i \\ 3 ].
	^ Array with: text size with: sorted asArray with: (bag occurrencesOf: 1)
]

{ #category : #pure }
Level0Fixture class >> hashedStructuresOf: anInteger [
	"F-34.3-191's computation (spec §2.2, §2.4): anInteger fresh identity keys, an IdentitySet and
	an IdentityDictionary keyed by them — the buckets chosen by the keys' identity hashes — and the
	hashes observed while building them: { keys. set. dictionary. hashes }. Inside an attempt every
	object it allocates is the attempt's own (ADR-022 B.2)."
	| keys set dictionary hashes |
	keys := (1 to: anInteger) collect: [ :i | Array with: i ].
	set := IdentitySet new.
	dictionary := IdentityDictionary new.
	keys do: [ :each |
		set add: each.
		dictionary at: each put: each first ].
	hashes := keys collect: [ :each | each identityHash ].
	^ Array with: keys with: set with: dictionary with: hashes
]

{ #category : #pure }
Level0Fixture class >> hashedStructuresOf: anInteger readingDatumOf: aFixture noting: aSymbol [
	"hashedStructuresOf:'s computation, then a read of aFixture's datum — an instance variable of an
	ordinary object, a guard inside an attempt (ADR-022 B.2), so that the attempt is dropped after
	its allocations — and a note aSymbol, which only an inline run reaches: { keys. set. dictionary.
	hashes. datum }."
	| structures datum |
	structures := self hashedStructuresOf: anInteger.
	datum := aFixture datum.
	Checkpoint reach: aSymbol.
	^ structures copyWith: datum
]

{ #category : #pure }
Level0Fixture class >> versionedAnswer [
	"{ #old. 5050 }, by a loop: F-34.3-191's code-change leg replaces this method through
	PackageManager apply: while an attempt of it is held (LevelZeroHashTest >>
	testACodeChangeDropsTheResultAtAcceptance), and restores it afterwards."
	| var sum |
	sum := 0.
	1 to: 100 do: [ :i | sum := sum + i ].
	^ Array with: #old with: sum
]

{ #category : #pure }
Level0Fixture class >> firstOf: anArray [
	"The first element of anArray, reached through a send: F-34.3-192's pure method with a lent
	operand, whose attempt — when it is issued at all — meets a guard at the read (ADR-022 B.2,
	C.1)."
	^ anArray first
]

{ #category : #pure }
Level0Fixture class >> sumIsEven: anInteger [
	"Whether 1 + … + anInteger is even, by sumTo:'s loop: a pure method answering a Boolean (the
	operand test of a conditional jump)."
	^ (self sumTo: anInteger) even
]

{ #category : #pure }
Level0Fixture class >> slowPure: anInteger [
	"anInteger, after a loop over 2000 like sumTo:'s: a pure method, a candidate send whose attempt
	lasts long enough that the continuation's segment runs on beside it (ADR-028 B.1, D.7: the
	callee of slot k is Level0Fixture slowPure: k), its answer known in advance. The loop is its own
	— a backward jump —, so that ADR-022 H.2's cost hint admits it (a loop or four sends; sending
	sumTo: instead made three sends and no candidate, slice WS-L2.1's finding)."
	| var sum |
	sum := 0.
	1 to: 2000 do: [ :i | sum := sum + i ].
	^ sum - 2001000 + anInteger
]

{ #category : #processes }
Level0Fixture class >> processNamed: aString [
	"Another process, named aString and finished: its name is another execution's state, which a
	transaction refuses (ADR-019 H.1) and broader Level 0's chain reads as outside one (ADR-028
	B.6; the review of slice WS-L2.1, finding 2). Its block is this method's, so that a doit asking
	for it keeps its own temporaries in its frame, where the chain can store a deferred result."
	^ [ Processor activeProcess name: aString. Processor activeProcess ] future value
]

{ #category : #guards }
Level0Fixture class >> sumTo: anInteger thenDatumOf: aFixture [
	"sumTo:, then the datum of aFixture, an ordinary object (ADR-022 B.2, C.7). No candidate under
	H.2's cost hint — three sends, no loop —, so it runs inline and only its inner sumTo: may be
	attempted; the guarded candidate, its loop its own, is Level0Kernels sumTo:thenDatumOf:, which
	Level0ProgressTest's thrashing workload sends since slice WS-K18."
	^ (self sumTo: anInteger) + aFixture datum
]

{ #category : #pure }
Level0Fixture class >> digitsOf: anInteger [
	"The decimal digits of anInteger, most significant first, as a fresh Array: a pure method whose
	result is an identity object (the operand tests)."
	| var rest digits |
	rest := anInteger.
	digits := OrderedCollection new.
	[ rest > 9 ] whileTrue: [
		digits addFirst: rest \\ 10.
		rest := rest // 10 ].
	digits addFirst: rest.
	^ digits asArray
]

{ #category : #accessing }
Level0Fixture >> datum [
	"The field: owned mutable storage, which no attempt reads (ADR-022 B.2)."
	^ datum
]

{ #category : #accessing }
Level0Fixture >> datum: anObject [
	datum := anObject
]

{ #category : #pure }
Level0Fixture >> sumTo: anInteger [
	"1 + 2 + … + anInteger by a loop, on an ordinary receiver whose slots this method's own code
	never reads (NO_RECEIVER_READ: the receiver admitted, ADR-022 C.1, F.3)."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum
]

{ #category : #operands }
Level0Fixture >> storeSumOf: anInteger [
	"Store the result of a pure send, still a deferred reference, into the receiver's field — a
	store into a heap slot, which resolves the value first (ADR-022 D.3, E.1 row 10) — and answer
	the field (the operand test of a store)."
	| sum |
	sum := Level0Fixture sumTo: anInteger.
	datum := sum.
	^ datum
]

{ #category : #actor }
Level0Fixture >> sum: anInteger [
	"Level0BarrierTest's actor turn (ADR-022 E.1 row 14): a pure send issued, its result never
	observed by the turn's own code, and the datum answered — the turn's end resolves the attempt
	first."
	| ignored |
	ignored := Level0Fixture sumTo: anInteger.
	^ datum
]
