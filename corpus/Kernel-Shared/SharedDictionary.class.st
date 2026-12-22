"I am a dictionary whose entries live in shared storage (spec §4.14; ADR-011 H.2; ADR-019 H.3): a
fixed number of bucket cells in one SharedStorage, each holding nil or an immutable chain of
SharedDictionaryEntry values, plus one cell for the entry count. Keys are compared with = and
placed by hash, so keys are values (a Symbol, a String, an Integer, an Association, ...); the
primitive validates every stored chain for repeated sharing, so a process-owned key or value fails
at:put: with BoundaryViolation before any cell changes (F-34.3-017). Looking a key up is one
linearizable read of its bucket, and a reader never sees a half-updated bucket, because a chain
is one value. Chains grow with collisions instead of probing across cells; choose the bucket
count (new:) near the expected number of entries.

Writers (M5; corpus/README.md's row M5–M6): an update reads its bucket and the count and writes
a new chain and a new count — a compound operation over two cells, which is atomic only in a
transaction (§3.2, §4.14.2) — so at:put:, removeKey:ifAbsent: and the store of at:ifAbsentPut:
each run inside Transaction atomic:, whose commit publishes the chain and the count as one event
(§3.3, §16.1). Any number of processes may write, each through its own facade over the read-write
reference: two writers of one bucket never lose each other's entry, because a commit that finds
its reads changed runs the update again, internally and unseen (§16.5), and a cancellation or a
failure inside an update leaves the dictionary as it was, the count exact. Called inside the
caller's own transaction an update is part of it (flattened nesting, §18.1), so

	Transaction atomic: [ counts at: #hits put: (counts at: #hits ifAbsent: [ 0 ]) + 1 ]

is an atomic increment, and several updates commit together or not at all. at:ifAbsentPut:
evaluates its block outside the transaction, at most once, when it finds no entry; when another
writer binds the key in between, that writer's value stays and the block's is dropped. An
exception an update signals inside its transaction — BoundaryViolation for an owned key or value,
OwnershipError through a read-only view — reaches the caller after the rollback as its typed
reconstruction, with its class and message and without resumption (§18.2–18.3, §19.11.8); the
blocks of at:ifAbsent:, removeKey:ifAbsent: and at:ifAbsentPut: run outside any transaction of
mine, so KeyNotFound is the ordinary exception.

Writers that must not retry — an update that is expensive to run again, or a key so contended
that rerunning loses more than waiting would — use the actor pattern instead: an actor owns an
ordinary Dictionary in its behaviour (Kernel-Actors), writers send it one-way messages and readers
request it; its turns run one at a time in acceptance order (§13.1, §15.3), so every update — a
read-modify-write included — is atomic with respect to every other without a retry, and keys and
values cross as the values a message carries (§15.1, §34.1):

	Registry >> at: aKey put: aValue [ ^ entries at: aKey put: aValue ]
	Registry >> at: aKey default: aValue [ ^ entries at: aKey ifAbsent: [ aValue ] ]
	Registry >> increment: aKey [ ^ entries at: aKey put: (entries at: aKey ifAbsent: [ 0 ]) + 1 ]

	registry := (Actor spawn: Registry) reference.
	registry send: #at:put: with: #port with: 8765.                  ""any number of writers""
	registry send: #increment: with: #hits.
	(registry request: #at:default: with: #hits with: 0) value          ""a reader""

A request answers a value — a reply cannot carry the actor's Dictionary or any other actor-owned
object (§15.5) — so a reader that needs many entries asks for them as a value it can build.

Readers: a process holding the read-only reference (readOnly reference, or the view readOnly)
builds its own facade with on: and reads; a write through a read-only view fails with
OwnershipError (§4.14.2, the primitive's own rule). Only the SharedReference crosses a boundary:
I am a process-owned facade that each side builds over the same reference, like SharedQueue.

I am an Iterable (ADR-010) over my values: do:, keysDo:, keysAndValuesDo: and associationsDo:
read every bucket in one transaction — a consistent snapshot of the whole dictionary, read-only,
so its commit takes no lock (ADR-019 D.5) — and then supply the entries bucket by bucket outside
it, so a callback block runs once per entry as ordinary local block input of the enumerating
process (§6.9.11), never inside a transaction of mine. keys, values, select: and collect: are such
snapshots; size and isEmpty read the count cell, one linearizable read. Inside one transaction
size and keys size always agree; outside one they are two reads, each consistent, possibly of two
moments. select: and collect: answer an owned Dictionary of the enumerating process, as
Dictionary's do (collect: with my keys, each at the block's value; D174 (5)); isCollection is false (I am not an owned collection).
§33.2 contract: enumeration is unordered (the buckets in the hash tables' one walk,
HashedCollection class >> slotsOf:do:); mutation only through at:put:, at:ifAbsentPut: and
removeKey:; results are owned by the caller; a failed or cancelled update leaves the dictionary
unchanged; inside Transaction atomic: my reads are the transaction's consistent view and my writes
are published by its commit, all at once (ADR-019 D.3-D.5). Effects (§30.1): managed reads and
managed writes of shared storage, never pure.

Copying (slice WS-K72, D178): copy answers a snapshot, an owned Dictionary of the caller holding
my entries, read in one transaction as collect: and select: read them — not a second facade over
my reference, through which a change would show in both; deepCopy answers me, a facade over shared
storage being a protocol object (D174 (3))."
Class {
	#name : #SharedDictionary,
	#superclass : #Iterable,
	#instVars : [ 'reference', 'bucketCount' ],
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedDictionary class >> new [
	"A fresh, empty dictionary of 32 buckets."
	^ self new: 32
]

{ #category : #'instance creation' }
SharedDictionary class >> new: anInteger [
	"A fresh, empty dictionary of anInteger buckets over fresh shared storage (§4.14.1); the
	receiver holds the read-write reference, which it hands to other writers through reference,
	and readers the read-only one."
	(anInteger isInteger and: [ anInteger >= 1 ]) ifFalse: [ ^ InvalidArgument signal: 'the bucket count must be a positive Integer' ].
	^ [ :dictionary | dictionary reference at: anInteger + 1 put: 0. dictionary ]
		value: (self on: (SharedStorage size: anInteger + 1 initial: nil))
]

{ #category : #'instance creation' }
SharedDictionary class >> on: aSharedReference [
	"A facade over the storage of an existing dictionary: read-write for a writer, read-only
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

{ #category : #private }
SharedDictionary >> chains [
	"The chain of every bucket, or nil for an empty one, as an owned Array of the caller, read in
	one transaction (ADR-019 H.3): a consistent snapshot of the whole dictionary. Outside a
	transaction it is one read-only attempt, which commits without a lock (D.5) and runs again
	when a writer commits a bucket it has already read; inside the caller's it is part of that
	transaction's view."
	^ Transaction atomic: [
		| chains |
		chains := Array new: bucketCount.
		1 to: bucketCount do: [ :index | chains at: index put: (reference at: index) ].
		chains ]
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
	"Bind aKey to aValue and answer aValue, in one transaction (ADR-019 H.3): the bucket receives a
	new chain and a new key advances the count, and the commit publishes both at once (§16.1), so
	no reader sees one without the other and a concurrent writer's update is never lost — a
	conflict runs this update again, internally (§16.5). The chain is validated for repeated
	sharing before the commit, so a process-owned key or value fails with BoundaryViolation and
	nothing changes (F-34.3-017); a read-only view fails with OwnershipError. Inside the caller's
	transaction it is part of that one (§18.1)."
	| index |
	index := self bucketIndexFor: aKey.
	^ Transaction atomic: [
		| chain |
		chain := reference at: index.
		(chain notNil and: [ chain includesKey: aKey ])
			ifTrue: [ reference at: index put: (chain withKey: aKey value: aValue) ]
			ifFalse: [
				reference at: index put: (SharedDictionaryEntry key: aKey value: aValue next: chain).
				reference at: bucketCount + 1 put: self size + 1 ].
		aValue ]
]

{ #category : #accessing }
SharedDictionary >> at: aKey ifAbsentPut: aBlock [
	"The value bound to aKey, binding the value of aBlock first when there is none (the familiar
	modern form, ADR-009 P10). aBlock runs outside any transaction of mine, at most once, when the
	first look finds no entry; its value is then bound in one transaction, unless another writer
	bound aKey meanwhile, whose value stays and is answered (ADR-019 H.3)."
	^ self at: aKey ifAbsent: [
		| value |
		value := aBlock value.
		Transaction atomic: [ self at: aKey ifAbsent: [ self at: aKey put: value ] ] ]
]

{ #category : #removing }
SharedDictionary >> removeKey: aKey [
	"Remove aKey's entry and answer its value; KeyNotFound when there is none."
	^ self removeKey: aKey ifAbsent: [ KeyNotFound signalFor: aKey ]
]

{ #category : #removing }
SharedDictionary >> removeKey: aKey ifAbsent: aBlock [
	"Remove aKey's entry and answer its value, or the value of aBlock when there is none. The
	bucket receives its chain without the entry and the count follows, in one transaction whose
	commit publishes both (ADR-019 H.3); aBlock runs after it, outside."
	| index removed |
	index := self bucketIndexFor: aKey.
	removed := Transaction atomic: [
		| chain |
		chain := reference at: index.
		(chain notNil and: [ chain includesKey: aKey ])
			ifTrue: [
				reference at: index put: (chain withoutKey: aKey).
				reference at: bucketCount + 1 put: self size - 1.
				chain ]
			ifFalse: [ nil ] ].
	removed isNil ifTrue: [ ^ aBlock value ].
	^ removed valueAt: aKey ifAbsent: [ nil ]
]

{ #category : #accessing }
SharedDictionary >> size [
	"The entry count: one linearizable read of the count cell, exact at that moment (every update
	publishes its chain and the count together)."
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
	"The keys as a fresh owned Array of the caller: one consistent snapshot (chains)."
	| keys |
	keys := OrderedCollection new.
	self keysDo: [ :each | keys add: each ].
	^ keys asArray
]

{ #category : #accessing }
SharedDictionary >> values [
	"The values as a fresh owned Array of the caller (one snapshot, as keys)."
	| values |
	values := OrderedCollection new.
	self do: [ :each | values add: each ].
	^ values asArray
]

{ #category : #enumerating }
SharedDictionary >> keysAndValuesDo: aBlock [
	"Evaluate aBlock with each key and value, bucket by bucket (unordered), over one consistent
	snapshot of every bucket (chains): aBlock runs after the snapshot's transaction, outside it.
	The buckets are placed by hash as a hash table's slots are, and follow their one walk
	(HashedCollection class >> slotsOf:do:)."
	HashedCollection slotsOf: self chains do: [ :chain |
		chain ifNotNil: [ chain keysAndValuesDo: aBlock ] ]
]

{ #category : #enumerating }
SharedDictionary >> do: aBlock [
	"Evaluate aBlock with each value (the Iterable contract, ADR-010): a managed read of
	shared storage, one snapshot, unordered."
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
	"An owned Dictionary of the caller with my keys, each at aBlock's result for its value, as
	Dictionary >> collect: answers since slice WS-L1c (D174 (5)); one snapshot of the entries, the
	block evaluated outside my transaction."
	| result |
	result := Dictionary new.
	self keysAndValuesDo: [ :key :value | result at: key put: (aBlock value: value) ].
	^ result
]

{ #category : #enumerating }
SharedDictionary >> select: aBlock [
	"An owned Dictionary of the caller holding the entries whose value satisfies aBlock: one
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

{ #category : #copying }
SharedDictionary >> copy [
	"A snapshot of my entries: an owned Dictionary of the caller, read in one transaction as
	collect: and select: read it (chains; slice WS-K72, D178). Not another SharedDictionary: a
	second facade over my reference would share my storage, a change through one showing through
	the other, and a new storage cannot be created inside a transaction (§4.14.1)."
	| result |
	result := Dictionary new.
	self keysAndValuesDo: [ :key :value | result at: key put: value ].
	^ result
]

{ #category : #copying }
SharedDictionary >> deepCopyInto: copies [
	"A facade over shared storage is a protocol object: its own deep copy (D174 (3)), where copy
	answers a snapshot."
	^ self
]

{ #category : #copying }
SharedDictionary >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
