"I am a cache of values over shared storage with any number of writers (ADR-014's D19 amendment,
item 3; ADR-019 K.2; ADR-021 F.2, slice WS-C8.1): a fixed number of bucket cells in one
SharedStorage, each holding nil or an immutable chain of SharedCacheEntry values, keys compared
with = and placed by hash. My contract is a cache's, not a dictionary's: a fill may be lost under
contention, but a bucket is never inconsistent.

- A lookup (at:ifAbsent:, at:ifAbsentPut:, includesKey:) is one linearizable read of the key's
  bucket; a chain is one value, so a reader never sees a half-updated bucket.
- A fill (at:ifAbsentPut: when the key is absent, at:put:) publishes a new chain into the bucket
  with one SharedReference at:put:, without a transaction: two processes filling the same bucket
  at once may overwrite each other, and the loser's entry is recomputed at its next lookup — the
  lost fill the contract allows. at:ifAbsentPut: evaluates its block outside any bucket write, at
  most once per caller. removeKey: and flush write the same way.
- Every stored key and value must be admissible for repeated sharing (BoundaryViolation
  otherwise, before any cell changes, F-34.3-017): values, read-only literals, shared references,
  protocol objects, classes.
- Inside a transaction (K.2): a lookup is a transactional read of its bucket, so an attempt never
  acts on an entry its view did not contain; a fill is deferred — recorded in the facade's pending
  map for the attempt, which the attempt's later lookups consult first (the map is owned state of
  the facade, so a retry or an abort rolls the entry back) — and published after the outer commit
  as an ordinary fill through Transaction afterCommit:, which a retry or an abort drops. A fill
  computed from tentative state therefore never publishes early, and two transactions filling one
  bucket never conflict over it. A value the boundary would refuse is refused inside the attempt
  (BoundaryViolation), so no commit is followed by a failed fill.

Only the SharedReference crosses a boundary: I am a process-owned facade each side builds over
the same reference (new: creates the storage, on: a facade over an existing reference, readOnly a
reader's view whose fills fail with OwnershipError), like SharedDictionary and SharedQueue. There
is no count cell and no enumeration: a cache answers what it holds at the moment it is asked. A
fill passes the checkpoint #sharedCacheFilling between its read of the bucket and its write, so a
test can script the lost fill. Effects (§30.1): managed reads and managed writes of shared
storage, never pure.

A limit (new: 64 keeping: 1000) is for a cache whose keys do not come to an end. It lies in one more cell
of the storage, the last: a bucket holds nil or an entry and never an Integer, so on: tells the two kinds
apart. Each bucket keeps its part, limit / buckets rounded up, and a fill of a full one leaves the end of the
chain out, which is the oldest fill. So there is no count over all and no second write, a lookup writes
nothing, and what goes is what was filled first, not what was used least. about 1000 is at most 1024 here
and fewer where the hashes are uneven.

Copying (slice WS-K72, D178): copy is refused (shouldNotImplement) — a cache promises no contents
and has no enumeration, and a second facade would share my pending fills; on: reference builds
another facade over the same storage —, and deepCopy answers me, a protocol object (D174 (3))."
Class {
	#name : #SharedCache,
	#superclass : #IdentityObject,
	#instVars : [ 'reference', 'bucketCount', 'limit', 'pending' ],
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedCache class >> new [
	"A fresh, empty cache of 32 buckets."
	^ self new: 32
]

{ #category : #'instance creation' }
SharedCache class >> new: anInteger [
	"A fresh, empty cache of anInteger buckets without a limit, over fresh shared storage (§4.14.1); the receiver
	holds the read-write reference, which it hands to other writers through reference, and
	readers the read-only one. TransactionEffectError inside a transaction (the storage's creation)."
	(anInteger isInteger and: [ anInteger >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the bucket count must be a positive Integer' ].
	^ self on: (SharedStorage size: anInteger initial: nil)
]

{ #category : #'instance creation' }
SharedCache class >> new: anInteger keeping: aLimit [
	"As new:, for about aLimit entries: a fill beyond that drops the oldest fill of its bucket. Never more
	buckets than entries are made, so that a small limit is kept too."
	| buckets storage |
	(anInteger isInteger and: [ anInteger >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the bucket count must be a positive Integer' ].
	(aLimit isInteger and: [ aLimit >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the number of entries to keep must be a positive Integer' ].
	buckets := anInteger min: aLimit.
	storage := SharedStorage size: buckets + 1 initial: nil.
	storage at: buckets + 1 put: aLimit.
	^ self on: storage
]

{ #category : #'instance creation' }
SharedCache class >> on: aSharedReference [
	"A facade over the storage of an existing cache: read-write for a writer, read-only for a
	reader that received the attenuated reference. Reads the last cell, which says whether there is a limit."
	(aSharedReference isKindOf: SharedReference) ifFalse: [ ^ InvalidArgument signal: 'a SharedCache is built over a SharedReference' ].
	aSharedReference size >= 1 ifFalse: [ ^ InvalidArgument signal: 'a SharedCache needs at least one bucket cell' ].
	^ self basicNew setReference: aSharedReference
]

{ #category : #initialization }
SharedCache >> setReference: aSharedReference [
	| last |
	reference := aSharedReference.
	bucketCount := aSharedReference size.
	last := aSharedReference at: bucketCount.
	last isInteger ifTrue: [
		limit := last.
		bucketCount := bucketCount - 1 ].
	pending := Dictionary new
]

{ #category : #accessing }
SharedCache >> reference [
	"The SharedReference over my storage, in my mode."
	^ reference
]

{ #category : #converting }
SharedCache >> readOnly [
	"A read-only view of the same storage, for readers (§4.14.3): its fills fail with
	OwnershipError. Not reversible."
	^ self class on: reference readOnly
]

{ #category : #testing }
SharedCache >> isReadOnly [
	^ reference isReadOnly
]

{ #category : #accessing }
SharedCache >> bucketCount [
	^ bucketCount
]

{ #category : #accessing }
SharedCache >> limit [
	"About how many entries I keep (new:keeping:), or nil: then I drop none by myself."
	^ limit
]

{ #category : #private }
SharedCache >> bucketIndexFor: aKey [
	"The cell of aKey's bucket: by the key's semantic hash (pure for a value key)."
	^ aKey hash \\ bucketCount + 1
]

{ #category : #private }
SharedCache >> chainFor: aKey [
	"The chain of aKey's bucket, or nil: one linearizable read (a transactional read inside an attempt)."
	^ reference at: (self bucketIndexFor: aKey)
]

{ #category : #accessing }
SharedCache >> at: aKey ifAbsent: aBlock [
	"The value cached under aKey, or the value of aBlock: one linearizable read of the bucket;
	inside a transaction the attempt's own deferred fill first (K.2)."
	Transaction isActive ifTrue: [ pending at: aKey ifPresent: [ :deferred | ^ deferred ] ].
	^ (self chainFor: aKey) ifNil: [ aBlock value ] ifNotNil: [ :chain | chain valueAt: aKey ifAbsent: aBlock ]
]

{ #category : #accessing }
SharedCache >> at: aKey ifAbsentPut: aBlock [
	"The value cached under aKey, filling it with the value of aBlock first when there is none.
	aBlock runs outside any bucket write, at most once per caller; the fill is one write of the
	bucket — lost when another writer fills the same bucket at the same time, in which case the
	next lookup recomputes it — or, inside a transaction, deferred to the commit (K.2)."
	^ self at: aKey ifAbsent: [ self fill: aKey with: aBlock value ]
]

{ #category : #accessing }
SharedCache >> at: aKey put: aValue [
	"Cache aValue under aKey and answer it: the fill itself (see at:ifAbsentPut:), which
	replaces an entry already present. BoundaryViolation for a key or value not admissible for
	repeated sharing, the cache unchanged; OwnershipError through a read-only view."
	^ self fill: aKey with: aValue
]

{ #category : #testing }
SharedCache >> includesKey: aKey [
	"Whether aKey is cached at this moment (or deferred by the current transaction)."
	(Transaction isActive and: [ pending includesKey: aKey ]) ifTrue: [ ^ true ].
	^ (self chainFor: aKey) ifNil: [ false ] ifNotNil: [ :chain | chain includesKey: aKey ]
]

{ #category : #removing }
SharedCache >> removeKey: aKey [
	"Drop aKey's entry and answer its value, or nil when there was none: one write of the bucket
	(a fill racing with it may win; a cache allows that). Inside a transaction the write is the
	attempt's, published at its commit, and the attempt's deferred fill of aKey is dropped."
	| index chain |
	Transaction isActive ifTrue: [ pending removeKey: aKey ifAbsent: [ nil ] ].
	index := self bucketIndexFor: aKey.
	chain := reference at: index.
	(chain notNil and: [ chain includesKey: aKey ]) ifFalse: [ ^ nil ].
	reference at: index put: (chain withoutKey: aKey).
	^ chain valueAt: aKey ifAbsent: [ nil ]
]

{ #category : #removing }
SharedCache >> flush [
	"Drop every entry: one write per bucket, and the current transaction's deferred fills."
	pending := Dictionary new.
	1 to: bucketCount do: [ :index | reference at: index put: nil ]
]

{ #category : #private }
SharedCache >> fill: aKey with: aValue [
	"The fill: deferred inside a transaction (K.2), one linearizable write of the bucket otherwise."
	Transaction isActive ifTrue: [ ^ self deferFill: aKey with: aValue ].
	^ self publishFill: aKey with: aValue
]

{ #category : #private }
SharedCache >> publishFill: aKey with: aValue [
	"Publish a new chain of aKey's bucket holding aValue under aKey: read the bucket, pass
	#sharedCacheFilling, write — one linearizable write, which a concurrent fill of the same
	bucket may overwrite (the lost fill). The write validates the chain (BoundaryViolation
	before the cell changes; OwnershipError through a read-only view). With a limit the new chain has
	no more entries than a bucket keeps, the oldest left out."
	| index chain var rest |
	index := self bucketIndexFor: aKey.
	chain := reference at: index.
	Checkpoint reach: #sharedCacheFilling.
	rest := chain ifNil: [ nil ] ifNotNil: [ :c | c withoutKey: aKey ].
	(limit isNil or: [ rest isNil ]) ifFalse: [
		| most |
		most := (limit + bucketCount - 1) // bucketCount - 1.
		rest size > most ifTrue: [ rest := rest first: most ] ].
	reference at: index put: (SharedCacheEntry key: aKey value: aValue next: rest).
	^ aValue
]

{ #category : #private }
SharedCache >> deferFill: aKey with: aValue [
	"ADR-019 K.2: record the fill for the attempt — pending is owned state of this facade, so a
	retry or an abort rolls the entry back — and publish it after the outer commit as an ordinary
	fill, if the attempt still holds it then (a removeKey: or flush in the attempt drops it, a
	later fill of the key replaces it); a key or value the boundary would refuse is refused here,
	inside the attempt."
	((aKey boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible
		or: [ (aValue boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible ])
		ifTrue: [ ^ BoundaryViolation signal: 'a cached key and value must be admissible for repeated sharing: only values, shared objects and protocol objects may be cached' ].
	pending at: aKey put: aValue.
	Transaction afterCommit: [
		pending at: aKey ifPresent: [ :current |
			pending removeKey: aKey.
			self publishFill: aKey with: current ] ].
	^ aValue
]

{ #category : #printing }
SharedCache >> printOn: aStream [
	aStream nextPutAll: 'a SharedCache('; print: bucketCount; nextPutAll: ' buckets '.
	limit ifNotNil: [ :most | aStream nextPutAll: 'keeping '; print: most; space ].
	aStream nextPutAll: reference mode; nextPut: $)
]

{ #category : #copying }
SharedCache >> copy [
	"Refused (slice WS-K72, D178): a copy of me has no meaning — a cache promises no contents and
	has no enumeration, and a second facade over my reference would share my pending fills;
	SharedCache on: reference builds another facade over the same storage."
	^ self shouldNotImplement
]

{ #category : #copying }
SharedCache >> deepCopyInto: copies [
	"A protocol object: my own deep copy (D174 (3)), where copy is refused."
	^ self
]

{ #category : #copying }
SharedCache >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
