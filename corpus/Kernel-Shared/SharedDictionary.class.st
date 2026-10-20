"I am a dictionary whose entries live in shared storage (spec §4.14; ADR-011 H.2): a fixed
number of bucket cells in one SharedStorage, each holding nil or an immutable chain of
SharedDictionaryEntry values, plus one cell for the entry count. Keys are compared with = and
placed by hash, so keys are values (a Symbol, a String, an Integer, an Association, ...); the
primitive validates every stored chain for repeated sharing, so a process-owned key or value fails
at:put: with BoundaryViolation before any cell changes (F-34.3-017). Looking a key up is one
linearizable read of its bucket; storing or removing publishes a new chain into the bucket with
one linearizable write (and the count with another), so a reader never sees a half-updated
bucket. Chains grow with collisions instead of probing across cells, which keeps every operation
on one cell; choose the bucket count (new:) near the expected number of entries.

Discipline, the ADR-011 default kept in M3 (ADR-017 open question 10): I have ONE WRITER — the
creating principal, by convention — and any number of readers. Nothing enforces it: two writers
of the same bucket would race on the read-rebuild-write of a chain and on the count, because
compound updates over several cells are atomic only inside Transaction atomic: (M5; the kernel's
adoption of it is the roadmap's M5–M6 row); a
second writer through a read-write reference is a race, not an error. Readers receive the
read-only reference (readOnly reference, or the view readOnly) and build their own facade with
on:; a write through a read-only view fails with OwnershipError before anything is inspected
(§4.14.2, the primitive's own rule). Only the SharedReference crosses a boundary: I am a
process-owned facade that each side builds over the same reference, like SharedQueue.

Several writers (M3): the multi-writer pattern is not a SharedDictionary but an actor that owns an
ordinary Dictionary in its behaviour (Kernel-Actors). Writers send it one-way messages, readers
request it; its turns run one at a time in acceptance order (§13.1, §15.3), so every update — a
read-modify-write included — is atomic with respect to every other, and keys and values cross as
the values a message carries (§15.1, §34.1):

	Registry >> at: aKey put: aValue [ ^ entries at: aKey put: aValue ]
	Registry >> at: aKey default: aValue [ ^ entries at: aKey ifAbsent: [ aValue ] ]
	Registry >> increment: aKey [ ^ entries at: aKey put: (entries at: aKey ifAbsent: [ 0 ]) + 1 ]

	registry := (Actor spawn: Registry) reference.
	registry send: #at:put: with: #port with: 8765.                  ""any number of writers""
	registry send: #increment: with: #hits.
	(registry request: #at:default: with: #hits with: 0) value          ""a reader""

A request answers a value — a reply cannot carry the actor's Dictionary or any other actor-owned
object (§15.5) — so a reader that needs many entries asks for them as a value it can build.

I am an Iterable (ADR-010) over my values: do:, keysDo:, keysAndValuesDo:, associationsDo:
supply the entries bucket by bucket, each bucket read once; the enumeration is a compound read,
consistent per bucket but not across buckets, repeatable while the writer does not change me
(a tier of its own: shared, repeatable while unmodified). size, isEmpty and keys are snapshots
of the same kind. select: answers an owned Dictionary and collect: an owned OrderedCollection of
the enumerating process, as Dictionary does; isCollection is false (I am not an owned
collection). Callback blocks are ordinary local block input invoked in the enumerating process
(§6.9.11). §33.2 contract: enumeration is unordered; mutation only through the writer's at:put:,
at:ifAbsentPut: and removeKey:; results are owned by the caller; a failed store leaves the
dictionary unchanged; cancellation between two cell writes may leave the count one behind the
chains (size is advisory); inside Transaction atomic: my reads are the transaction's consistent
view and my writes are published by its commit, all at once (ADR-019 D.3-D.5).
Effects (§30.1): managed reads and managed writes of shared storage, never pure."
Class {
	#name : #SharedDictionary,
	#superclass : #Iterable,
	#instVars : [ 'reference', 'bucketCount' ],
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedDictionary class >> new [
	"A fresh, empty dictionary of 32 buckets whose writer is the current process."
	^ self new: 32
]

{ #category : #'instance creation' }
SharedDictionary class >> new: anInteger [
	"A fresh, empty dictionary of anInteger buckets over fresh shared storage (§4.14.1); the
	receiver holds the read-write reference and is the writer by convention."
	(anInteger isInteger and: [ anInteger >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the bucket count must be a positive Integer' ].
	^ [ :dictionary | dictionary reference at: anInteger + 1 put: 0. dictionary ]
		value: (self on: (SharedStorage size: anInteger + 1 initial: nil))
]

{ #category : #'instance creation' }
SharedDictionary class >> on: aSharedReference [
	"A facade over the storage of an existing dictionary: read-write for the writer, read-only
	for a reader that received the attenuated reference."
	(aSharedReference isKindOf: SharedReference) ifFalse: [ ^ InvalidArgument signal: 'a SharedDictionary is built over a SharedReference' ].
	aSharedReference size >= 2 ifFalse: [ ^ InvalidArgument signal: 'a SharedDictionary needs at least one bucket cell and the count cell' ].
	^ self basicNew setReference: aSharedReference
]

{ #category : #initialization }
SharedDictionary >> setReference: aSharedReference [
	reference := aSharedReference.
	bucketCount := aSharedReference size - 1
]

{ #category : #accessing }
SharedDictionary >> reference [
	"The SharedReference over my storage, in my mode."
	^ reference
]

{ #category : #converting }
SharedDictionary >> readOnly [
	"A read-only view of the same storage, for readers (§4.14.3): its writes fail with
	OwnershipError. Not reversible."
	^ self class on: reference readOnly
]

{ #category : #testing }
SharedDictionary >> isReadOnly [
	^ reference isReadOnly
]

{ #category : #accessing }
SharedDictionary >> bucketCount [
	^ bucketCount
]

{ #category : #private }
SharedDictionary >> bucketIndexFor: aKey [
	"The cell of aKey's bucket: by the key's semantic hash (pure for a value key)."
	^ aKey hash \\ bucketCount + 1
]

{ #category : #private }
SharedDictionary >> chainFor: aKey [
	"The chain of aKey's bucket, or nil: one linearizable read."
	^ reference at: (self bucketIndexFor: aKey)
]

{ #category : #accessing }
SharedDictionary >> at: aKey [
	"The value bound to aKey; KeyNotFound when there is none."
	^ self at: aKey ifAbsent: [ KeyNotFound signalFor: aKey ]
]

{ #category : #accessing }
SharedDictionary >> at: aKey ifAbsent: aBlock [
	"The value bound to aKey, or the value of aBlock. One linearizable read of the bucket."
	^ (self chainFor: aKey) ifNil: [ aBlock value ] ifNotNil: [ :chain | chain valueAt: aKey ifAbsent: aBlock ]
]

{ #category : #accessing }
SharedDictionary >> at: aKey ifPresent: aBlock [
	"The value of aBlock with the value bound to aKey, or nil when there is none."
	| chain |
	chain := self chainFor: aKey.
	chain isNil ifTrue: [ ^ nil ].
	^ aBlock value: (chain valueAt: aKey ifAbsent: [ ^ nil ])
]

{ #category : #accessing }
SharedDictionary >> at: aKey put: aValue [
	"Writer only: bind aKey to aValue and answer aValue. The bucket receives a new chain with
	one linearizable write — the chain is validated for repeated sharing first, so a
	process-owned key or value fails with BoundaryViolation and nothing changes (F-34.3-017);
	a read-only view fails with OwnershipError. A new key then advances the count."
	| index chain |
	index := self bucketIndexFor: aKey.
	chain := reference at: index.
	(chain notNil and: [ chain includesKey: aKey ])
		ifTrue: [ reference at: index put: (chain withKey: aKey value: aValue) ]
		ifFalse: [
			reference at: index put: (SharedDictionaryEntry key: aKey value: aValue next: chain).
			reference at: bucketCount + 1 put: self size + 1 ].
	^ aValue
]

{ #category : #accessing }
SharedDictionary >> at: aKey ifAbsentPut: aBlock [
	"Writer only: the value bound to aKey, binding the value of aBlock first when there is none
	(the familiar modern form, ADR-009 P10; one writer, so the check and the store cannot race
	with another writer)."
	^ self at: aKey ifAbsent: [ self at: aKey put: aBlock value ]
]

{ #category : #removing }
SharedDictionary >> removeKey: aKey [
	"Writer only: remove aKey's entry and answer its value; KeyNotFound when there is none."
	^ self removeKey: aKey ifAbsent: [ KeyNotFound signalFor: aKey ]
]

{ #category : #removing }
SharedDictionary >> removeKey: aKey ifAbsent: aBlock [
	"Writer only: remove aKey's entry and answer its value, or the value of aBlock when there
	is none. The bucket receives its chain without the entry with one linearizable write; the
	count follows."
	| index chain value |
	index := self bucketIndexFor: aKey.
	chain := reference at: index.
	(chain isNil or: [ (chain includesKey: aKey) not ]) ifTrue: [ ^ aBlock value ].
	value := chain valueAt: aKey ifAbsent: [ nil ].
	reference at: index put: (chain withoutKey: aKey).
	reference at: bucketCount + 1 put: self size - 1.
	^ value
]

{ #category : #accessing }
SharedDictionary >> size [
	"The entry count, a snapshot: one linearizable read of the count cell."
	^ (reference at: bucketCount + 1) ifNil: [ 0 ]
]

{ #category : #testing }
SharedDictionary >> isEmpty [
	^ self size = 0
]

{ #category : #testing }
SharedDictionary >> notEmpty [
	^ self isEmpty not
]

{ #category : #testing }
SharedDictionary >> includesKey: aKey [
	^ (self chainFor: aKey) ifNil: [ false ] ifNotNil: [ :chain | chain includesKey: aKey ]
]

{ #category : #accessing }
SharedDictionary >> keys [
	"The keys as a fresh owned Array of the caller: a compound read, consistent per bucket,
	not across buckets."
	| keys |
	keys := OrderedCollection new.
	self keysDo: [ :each | keys add: each ].
	^ keys asArray
]

{ #category : #accessing }
SharedDictionary >> values [
	"The values as a fresh owned Array of the caller (a compound read, as keys)."
	| values |
	values := OrderedCollection new.
	self do: [ :each | values add: each ].
	^ values asArray
]

{ #category : #enumerating }
SharedDictionary >> keysAndValuesDo: aBlock [
	"Evaluate aBlock with each key and value, bucket by bucket (unordered); each bucket is read
	once, so the enumeration is consistent per bucket and not across buckets."
	1 to: bucketCount do: [ :index |
		(reference at: index) ifNotNil: [ :chain | chain keysAndValuesDo: aBlock ] ]
]

{ #category : #enumerating }
SharedDictionary >> do: aBlock [
	"Evaluate aBlock with each value (the Iterable contract, ADR-010): a managed read of
	shared storage, unordered, repeatable while the writer does not change me."
	self keysAndValuesDo: [ :key :value | aBlock value: value ]
]

{ #category : #enumerating }
SharedDictionary >> keysDo: aBlock [
	self keysAndValuesDo: [ :key :value | aBlock value: key ]
]

{ #category : #enumerating }
SharedDictionary >> associationsDo: aBlock [
	"Evaluate aBlock with a fresh key -> value Association per entry."
	self keysAndValuesDo: [ :key :value | aBlock value: key -> value ]
]

{ #category : #enumerating }
SharedDictionary >> collect: aBlock [
	"An owned OrderedCollection of the caller holding aBlock's result for each value, as
	Dictionary >> collect: does."
	| result |
	result := OrderedCollection new.
	self do: [ :each | result add: (aBlock value: each) ].
	^ result
]

{ #category : #enumerating }
SharedDictionary >> select: aBlock [
	"An owned Dictionary of the caller holding the entries whose value satisfies aBlock: a
	snapshot, as keys."
	| result |
	result := Dictionary new.
	self keysAndValuesDo: [ :key :value | (aBlock value: value) ifTrue: [ result at: key put: value ] ].
	^ result
]

{ #category : #printing }
SharedDictionary >> printOn: aStream [
	aStream nextPutAll: 'a SharedDictionary('; print: self size; space; nextPutAll: reference mode; nextPut: $)
]
