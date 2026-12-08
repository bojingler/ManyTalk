"I map identity objects to values, each key held weakly through an Ephemeron (ADR-023 A; spec
§28.4): when nothing outside me reaches a key, its entry may vanish at any collection — I no longer
include the key and have released its value, even a value that refers back to the key, since an
ephemeron's value part does not keep its key alive. Keys are distinct by identity (== and
identityHash, which is definitive from allocation and survives every relocation, §2.2, so I never
rehash after a collection); do: and valuesDo: visit the values.

Entries (A.3; the owner's decision D47). A key is an identity object of any region or kind — a
process's or an actor's object, a region-0 object, a class, a protocol object such as an
ActorReference or a SharedReference. at:put: and at:ifAbsentPut: refuse nil and every value as a
key with InvalidArgument before any change — an immediate, true, false, a String, a Symbol or any
other value, one that embeds identity objects included (key the entry by the identity object
itself) —, at:ifAbsentPut: before it evaluates its block, since a value has no allocation lifetime
to end (§1.2). The value of an entry is any object, a value included, held while its key lives. A
lookup takes any object and answers as for a key never stored: at:ifAbsent: evaluates its block,
at:ifPresent: answers nil, includesKey: false, and at: and removeKey: signal KeyNotFound for nil
and every value.

The contract (A.4), final whatever the runtime does:
1. An entry whose key something else reaches — a temporary, a field, a frame of any process, a
   message, a queue, an undo log — is never lost: its value changes only by the program's own
   stores, and it goes only by removeKey: or removeAll.
2. An entry whose key nothing else reaches may vanish at any collection, and any allocation may
   start one, without a message to me: I no longer include the key from then on and have released
   its value, and the entry never returns. When, and whether, a given collection clears it is not
   promised.
3. keysAndValuesDo:, keysDo:, valuesDo: and do: supply each live entry once, the block's arguments
   holding the key and its value for that evaluation; size and isEmpty count the live entries when
   they are asked, by a pass over my slots (O(capacity)), and an entry counted may vanish at any
   later collection.
4. Derived collections are strong snapshots: collect:, select: and reject: (and so
   intersection: and difference:, slice WS-L1c) answer IdentityDictionaries (my species) from
   each live key to its collected or selected value, keys, values, associations and asArray
   (the values) answer Arrays; only copy answers a WeakIdentityKeyDictionary, weak like me, with
   ephemerons of its own — and deepCopy, rebuilt by
   storing the deep copy of each live entry's value at the deep copy of its key (D174 (3); slice
   WS-L1a), each placed by the copied key's own identity hash: a copied key is held weakly there
   too, so an entry whose copied key nothing else reaches, the rest of the copied graph included,
   may vanish at any collection.
5. Nothing is finalized: no message is sent to or about a key or its value when its entry vanishes
   (Companion §1.4).
6. Effects (§30.1): at:put:, at:ifAbsentPut:, removeKey: and removeAll are managed writes, the
   lookups and the enumerations managed reads of owned storage, never pure or immutable reads, so
   no restricted Level 0 attempt reads me (ADR-023 C.4).
My do: is ADR-010's weak tier (A.5): an immutable read of the receiver in that record's sense,
repeatable for the entries whose keys something else holds.

What the runtime does is no promise, and no code may rely on it. Since slice WS-W2.2 my
ephemerons are of the heap's ephemeron format (ADR-023 D.1): where a private region holds them, a
collection that finds nothing but ephemerons' value parts reaching a key clears its entry's
Ephemeron — key and value together, a tombstone from then on —, even when the value, or another
entry's value, refers back to the key; an entry whose key only another entry's value reaches
lives exactly as long as that entry. M8's runtime holds them strongly in region 0 and shared
regions, in lent storage and while my owner is inside a transaction (B.2, C.2, C.3). A key's store
refuses a value by its header's branch as well (Ephemeron's primitive; D47), so that a class
redefining isValue cannot pass. In the first step, W1, my ephemerons held their keys and values
strongly.

Representation (A.7). Open addressing over a strong Array, probed linearly from the key's
identityHash \\ capacity. A slot holds an Ephemeron — live, or cleared, which is a tombstone —,
nil — a tombstone, an entry removed — or the empty marker, a private object (an instance of mine
without slots) that my class-side initialize binds at boot to the sealed class variable Empty. A
probe passes tombstones and the entries whose key it does not seek and stops at its key's entry or
at the marker; an insertion puts a new Ephemeron into the first tombstone it passed, else into the
empty slot. tally counts the slots that are not empty, an upper bound on the live entries, and
drives the growth as WeakIdentitySet's does: past three quarters of the capacity a rehash drops the
tombstones, doubling the capacity when more than half of the slots held live entries. I am an
ordinary owned collection and may be subclassed."
Class {
	#name : #WeakIdentityKeyDictionary,
	#superclass : #Collection,
	#instVars : [ 'slots', 'tally' ],
	#classVars : [ 'Empty' ],
	#category : 'Kernel-Collections'
}

{ #category : #'class initialization' }
WeakIdentityKeyDictionary class >> initialize [
	"Boot phase (ADR-014 §1): the empty marker, a region-0 object nothing else is — an instance of
	mine without slots, never answered to a caller (ADR-023 A.7)."
	Empty := self basicNew setCapacity: 0
]

{ #category : #'instance creation' }
WeakIdentityKeyDictionary class >> new [
	^ self new: 8
]

{ #category : #'instance creation' }
WeakIdentityKeyDictionary class >> new: capacity [
	"An empty dictionary with room for about capacity entries before it grows. An Error before the
	marker exists, as WeakIdentitySet class >> new: says."
	Empty isNil ifTrue: [ ^ self error: 'WeakIdentityKeyDictionary new: before WeakIdentityKeyDictionary initialize ran' ].
	^ self basicNew setCapacity: (capacity max: 4) * 2
]

{ #category : #initialization }
WeakIdentityKeyDictionary >> setCapacity: capacity [
	"A fresh table of capacity empty slots (ADR-023 A.7)."
	slots := Array new: capacity.
	1 to: capacity do: [ :index | slots at: index put: Empty ].
	tally := 0
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> at: aKey [
	"aKey's value; KeyNotFound when aKey is not a live key — nil and a value never are."
	^ self at: aKey ifAbsent: [ KeyNotFound signalFor: aKey ]
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> at: aKey ifAbsent: aBlock [
	"aKey's value, or aBlock's value when aKey is not a live key — nil and a value never are. A
	managed read."
	| entry |
	aKey isValue ifTrue: [ ^ aBlock value ].
	entry := self entryFor: aKey.
	entry isNil ifTrue: [ ^ aBlock value ].
	^ entry value
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> at: aKey ifPresent: aBlock [
	"aBlock's value for aKey's value when aKey is a live key, else nil. A managed read."
	| entry |
	aKey isValue ifTrue: [ ^ nil ].
	entry := self entryFor: aKey.
	entry isNil ifTrue: [ ^ nil ].
	^ aBlock value: entry value
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> at: aKey ifAbsentPut: aBlock [
	"aKey's value; when aKey is not a key, aBlock's value stored under it and answered. nil and
	every value are refused as the key with InvalidArgument before aBlock is evaluated (ADR-023
	A.3, D47). A managed write when it stores."
	aKey isNil ifTrue: [ ^ self refuseNilKey ].
	aKey isValue ifTrue: [ ^ self refuseValueKey: aKey ].
	^ self at: aKey ifAbsent: [ self at: aKey put: aBlock value ]
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> at: aKey put: anObject [
	"Store anObject, any object, as the value of aKey, an identity object, and answer it. nil and
	every value are refused as the key with InvalidArgument before any change (ADR-023 A.3, D47). A
	new key gets an Ephemeron of its own in the first tombstone its probe passed, else in the empty
	slot it stopped at (A.7). A managed write."
	| index slot |
	aKey isNil ifTrue: [ ^ self refuseNilKey ].
	aKey isValue ifTrue: [ ^ self refuseValueKey: aKey ].
	index := self scanFor: aKey.
	slot := slots at: index.
	(self keyOfSlot: slot) == aKey ifTrue: [
		slot value: anObject.
		^ anObject ].
	slots at: index put: (Ephemeron key: aKey value: anObject).
	slot == Empty ifTrue: [
		tally := tally + 1.
		self fullCheck ].
	^ anObject
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> keys [
	"A strong snapshot of the live keys, an Array (ADR-023 A.4 item 4)."
	| result |
	result := OrderedCollection new.
	self keysDo: [ :each | result add: each ].
	^ result asArray
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> values [
	"A strong snapshot of the live entries' values, an Array (ADR-023 A.4 item 4)."
	| result |
	result := OrderedCollection new.
	self valuesDo: [ :each | result add: each ].
	^ result asArray
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> associations [
	"A strong snapshot of the live entries, an Array of key -> value Associations (ADR-023 A.4 item
	4)."
	| result |
	result := OrderedCollection new.
	self keysAndValuesDo: [ :aKey :aValue | result add: aKey -> aValue ].
	^ result asArray
]

{ #category : #accessing }
WeakIdentityKeyDictionary >> species [
	"Derived collections are strong snapshots (ADR-023 A.4 item 4): collect:, select: and reject:
	answer IdentityDictionaries; copy alone answers a WeakIdentityKeyDictionary."
	^ IdentityDictionary
]

{ #category : #adding }
WeakIdentityKeyDictionary >> add: anAssociation [
	"Store anAssociation's value under its key, with at:put:'s refusals, and answer anAssociation."
	self at: anAssociation key put: anAssociation value.
	^ anAssociation
]

{ #category : #removing }
WeakIdentityKeyDictionary >> removeKey: aKey [
	"Remove aKey's entry and answer its value; KeyNotFound when aKey is not a live key."
	^ self removeKey: aKey ifAbsent: [ KeyNotFound signalFor: aKey ]
]

{ #category : #removing }
WeakIdentityKeyDictionary >> removeKey: aKey ifAbsent: aBlock [
	"Remove aKey's entry and answer its value, or answer aBlock's value when aKey is not a live
	key — nil and a value never are. Its slot becomes a tombstone (ADR-023 A.7). A managed write."
	| index slot |
	aKey isValue ifTrue: [ ^ aBlock value ].
	index := self scanFor: aKey.
	slot := slots at: index.
	(self keyOfSlot: slot) == aKey ifFalse: [ ^ aBlock value ].
	slots at: index put: nil.
	^ slot value
]

{ #category : #removing }
WeakIdentityKeyDictionary >> remove: anObject ifAbsent: aBlock [
	"A dictionary removes by key (removeKey:ifAbsent:), as Dictionary does."
	^ self shouldNotImplement
]

{ #category : #removing }
WeakIdentityKeyDictionary >> removeAll [
	"Remove every entry; the capacity stays. A managed write."
	self setCapacity: slots size
]

{ #category : #testing }
WeakIdentityKeyDictionary >> includesKey: aKey [
	"Whether aKey itself (==) is a live key; false for nil and every value. A managed read."
	aKey isValue ifTrue: [ ^ false ].
	^ (self entryFor: aKey) notNil
]

{ #category : #testing }
WeakIdentityKeyDictionary >> isEmpty [
	"Whether no live entry remains, now (ADR-023 A.4 item 3): a pass that stops at the first."
	self keysAndValuesDo: [ :aKey :aValue | ^ false ].
	^ true
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> keysAndValuesDo: aBlock [
	"Evaluate aBlock with each live key and its value, once each, in slot order; the arguments hold
	them for that evaluation (ADR-023 A.4 item 3). A managed read; ADR-010's weak tier."
	slots do: [ :slot |
		| entryKey |
		entryKey := self keyOfSlot: slot.
		entryKey isNil ifFalse: [ aBlock value: entryKey value: slot value ] ]
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> keysDo: aBlock [
	self keysAndValuesDo: [ :aKey :aValue | aBlock value: aKey ]
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> valuesDo: aBlock [
	self keysAndValuesDo: [ :aKey :aValue | aBlock value: aValue ]
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> do: aBlock [
	"Evaluate aBlock with the value of each live entry, as Dictionary >> do: does."
	self valuesDo: aBlock
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> flatCollect: aBlock [
	"Dictionary's (slice WS-L1c): over a strong snapshot of the live values, an Array."
	^ self values flatCollect: aBlock
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> groupedBy: aBlock [
	"Dictionary's (slice WS-L1c): the live values grouped, each group an Array."
	^ self values groupedBy: aBlock
]

{ #category : #'set operations' }
WeakIdentityKeyDictionary >> union: aCollection [
	"Dictionary's (slice WS-L1c): the live values and then aCollection's elements, each once, an
	Array."
	^ self values union: aCollection
]

{ #category : #'set operations' }
WeakIdentityKeyDictionary >> intersection: aCollection [
	"Dictionary's (slice WS-L1c): a filter, as difference: is one through reject: — a strong
	snapshot, an IdentityDictionary of the live entries whose values aCollection includes, as
	select: answers it."
	^ self select: [ :each | aCollection includes: each ]
]

{ #category : #converting }
WeakIdentityKeyDictionary >> asDictionary [
	"A strong snapshot (ADR-023 A.4 item 4): an IdentityDictionary of the live entries, as
	collect: answers one."
	^ self collect: [ :each | each ]
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> collect: aBlock [
	"A strong snapshot (ADR-023 A.4 item 4): an IdentityDictionary from each live key to aBlock's
	value for its value."
	| result |
	result := self species new.
	self keysAndValuesDo: [ :aKey :aValue | result at: aKey put: (aBlock value: aValue) ].
	^ result
]

{ #category : #enumerating }
WeakIdentityKeyDictionary >> select: aBlock [
	"A strong snapshot (ADR-023 A.4 item 4): an IdentityDictionary of the live entries whose value
	satisfies aBlock."
	| result |
	result := self species new.
	self keysAndValuesDo: [ :aKey :aValue | (aBlock value: aValue) ifTrue: [ result at: aKey put: aValue ] ].
	^ result
]

{ #category : #converting }
WeakIdentityKeyDictionary >> asArray [
	"The live entries' values, a strong snapshot (ADR-023 A.4 item 4)."
	^ self values
]

{ #category : #copying }
WeakIdentityKeyDictionary >> postCopy [
	"A copy is weak like me and holds ephemerons of its own, so that a store into it never changes
	me (ADR-023 A.4 item 4); a cleared ephemeron becomes a tombstone."
	slots := slots collect: [ :slot | self copyOfSlot: slot ]
]

{ #category : #copying }
WeakIdentityKeyDictionary >> deepCopyInto: copies [
	"A WeakIdentityKeyDictionary recorded in copies before my entries are visited, holding the deep
	copy of each live entry's value at the deep copy of its key, stored afresh (D174 (3); slice
	WS-L1a): a copied key has an identity hash of its own, so a slot-by-slot copy would leave its
	entry where a probe for it never looks. The copied keys are held weakly, as mine are; copies
	holds them until the deep copy is done."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy setCapacity: slots size.
	self keysAndValuesDo: [ :key :value |
		copy at: (key deepCopyIn: copies) put: (value deepCopyIn: copies) ].
	^ copy
]

{ #category : #copying }
WeakIdentityKeyDictionary >> deepCopySnapshotIn: copies [
	"I am a shared dictionary's snapshot (atomicCopy), my table and its ephemerons my own
	(postCopy): kept as I am when each live key and value is its own deep copy, else rebuilt from
	their deep copies, each key placed by its own identity hash, and when the caller does not own
	my table (HashedCollection >> deepCopySnapshotIn:; slice WS-K72, D178)."
	| source |
	(slots isOwnedByCaller and: [ self keepsEntriesInDeepCopy: copies ]) ifTrue: [ ^ self ].
	source := self shallowCopy.
	self setCapacity: slots size.
	source keysAndValuesDo: [ :key :value |
		self at: (key deepCopyIn: copies) put: (value deepCopyIn: copies) ]
]

{ #category : #copying }
WeakIdentityKeyDictionary >> keepsEntriesInDeepCopy: copies [
	"Whether each live key and value of mine is its own deep copy."
	self keysAndValuesDo: [ :key :value |
		((key deepCopyIn: copies) == key and: [ (value deepCopyIn: copies) == value ])
			ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #printing }
WeakIdentityKeyDictionary >> printElementsOn: aStream [
	aStream nextPut: $(.
	self associations do: [ :each | aStream print: each ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]

{ #category : #private }
WeakIdentityKeyDictionary >> keyOfSlot: slot [
	"The live key a slot holds: nil for the empty marker, a tombstone and a cleared Ephemeron."
	(slot == Empty or: [ slot isNil ]) ifTrue: [ ^ nil ].
	^ slot key
]

{ #category : #private }
WeakIdentityKeyDictionary >> entryFor: aKey [
	"aKey's live Ephemeron, or nil."
	| slot |
	slot := slots at: (self scanFor: aKey).
	(self keyOfSlot: slot) == aKey ifFalse: [ ^ nil ].
	^ slot
]

{ #category : #private }
WeakIdentityKeyDictionary >> copyOfSlot: slot [
	"A copy's slot: the marker, a tombstone (nil, for a removal or a cleared Ephemeron) or a new
	Ephemeron on the same key and value."
	| entryKey |
	slot == Empty ifTrue: [ ^ Empty ].
	entryKey := self keyOfSlot: slot.
	entryKey isNil ifTrue: [ ^ nil ].
	^ Ephemeron key: entryKey value: slot value
]

{ #category : #private }
WeakIdentityKeyDictionary >> scanFor: aKey [
	"The index of the slot holding aKey's live Ephemeron, else of the slot an insertion of aKey
	takes: the first tombstone the probe passed, else the empty slot it stopped at (ADR-023 A.7).
	At least a quarter of the slots are empty, so the probe ends within the capacity."
	| capacity start var index var tombstone |
	capacity := slots size.
	start := aKey identityHash \\ capacity + 1.
	index := start.
	tombstone := 0.
	[
		| slot slotKey |
		slot := slots at: index.
		slot == Empty ifTrue: [ ^ tombstone = 0 ifTrue: [ index ] ifFalse: [ tombstone ] ].
		slotKey := self keyOfSlot: slot.
		slotKey == aKey ifTrue: [ ^ index ].
		(slotKey isNil and: [ tombstone = 0 ]) ifTrue: [ tombstone := index ].
		index := index \\ capacity + 1.
		index = start ] whileFalse.
	tombstone = 0 ifFalse: [ ^ tombstone ].
	^ self error: 'weak hash table is full'
]

{ #category : #private }
WeakIdentityKeyDictionary >> fullCheck [
	"Rehash once more than three quarters of the slots are not empty (ADR-023 A.7)."
	tally * 4 > (slots size * 3) ifTrue: [ self rehash ]
]

{ #category : #private }
WeakIdentityKeyDictionary >> rehash [
	"Re-insert the live entries — their Ephemerons themselves — into a fresh Array, dropping the
	tombstones: of twice the capacity when more than half of the slots hold live entries, of the
	same capacity otherwise (ADR-023 A.7). The old table is an immutable local; each key is held
	in a temporary while its entry is stored again."
	| old var live |
	old := slots.
	live := 0.
	old do: [ :slot | (self keyOfSlot: slot) isNil ifFalse: [ live := live + 1 ] ].
	self setCapacity: (live * 2 > old size ifTrue: [ old size * 2 ] ifFalse: [ old size ]).
	old do: [ :slot |
		| entryKey |
		entryKey := self keyOfSlot: slot.
		entryKey isNil ifFalse: [
			slots at: (self scanFor: entryKey) put: slot.
			tally := tally + 1 ] ]
]

{ #category : #private }
WeakIdentityKeyDictionary >> refuseNilKey [
	^ InvalidArgument signal: 'nil cannot be a key of a ' , self class name
]

{ #category : #private }
WeakIdentityKeyDictionary >> refuseValueKey: aValue [
	"A value is refused as a key (ADR-023 A.3, the owner's decision D47)."
	^ InvalidArgument signal: self class name , ' refuses a value as a key (an instance of ' , aValue class name , '): a value has no lifetime to end (ADR-023 A.3, D47)'
]
