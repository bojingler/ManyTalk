"I am one entry of a SharedCache bucket chain (ADR-021 F.2; ADR-014's D19 amendment, item 3): a
value holding a key, its value and the next entry of the chain, or nil at the end. A whole chain is
one immutable value, so a fill publishes a changed chain into its bucket cell with one linearizable
write and a reader that reads the cell sees a complete chain, never a half-updated one (§4.14.2) —
the reason the cache chains instead of probing across cells, as SharedDictionaryEntry does for
SharedDictionary. All three fields are my equality key. withoutKey: is pure: it answers a new
chain and changes nothing. Being a value I cross boundaries with the storage, provided my key and
value do (the cell write validates the chain, F-34.3-017)."
Class {
	#name : #SharedCacheEntry,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #value, #next ],
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedCacheEntry class >> key: aKey value: aValue next: anEntryOrNil [
	^ self basicNew setKey: aKey value: aValue next: anEntryOrNil; complete
]

{ #category : #initialization }
SharedCacheEntry >> setKey: aKey value: aValue next: anEntryOrNil [
	key := aKey.
	value := aValue.
	next := anEntryOrNil
]

{ #category : #accessing }
SharedCacheEntry >> key [
	^ key
]

{ #category : #accessing }
SharedCacheEntry >> value [
	^ value
]

{ #category : #accessing }
SharedCacheEntry >> next [
	"The rest of the chain, or nil."
	^ next
]

{ #category : #accessing }
SharedCacheEntry >> size [
	"The number of entries in the chain from me on. Pure."
	^ 1 + (next ifNil: [ 0 ] ifNotNil: [ :rest | rest size ])
]

{ #category : #accessing }
SharedCacheEntry >> valueAt: aKey ifAbsent: aBlock [
	"The value bound to aKey (by =) in the chain from me on, or the value of aBlock. Pure."
	key = aKey ifTrue: [ ^ value ].
	^ next ifNil: [ aBlock value ] ifNotNil: [ :rest | rest valueAt: aKey ifAbsent: aBlock ]
]

{ #category : #testing }
SharedCacheEntry >> includesKey: aKey [
	key = aKey ifTrue: [ ^ true ].
	^ next notNil and: [ next includesKey: aKey ]
]

{ #category : #converting }
SharedCacheEntry >> withoutKey: aKey [
	"A chain like the receiver's without the entry of aKey, or nil when nothing remains. Pure."
	key = aKey ifTrue: [ ^ next ].
	^ self class key: key value: value next: (next ifNil: [ nil ] ifNotNil: [ :rest | rest withoutKey: aKey ])
]

{ #category : #converting }
SharedCacheEntry >> first: anInteger [
	"A chain of the anInteger entries from me on, the newest ones, or of all if there are fewer; nil for 0. Pure."
	anInteger < 1 ifTrue: [ ^ nil ].
	next isNil ifTrue: [ ^ self ].
	^ self class key: key value: value next: (next first: anInteger - 1)
]

{ #category : #enumerating }
SharedCacheEntry >> keysAndValuesDo: aBlock [
	"Evaluate aBlock (ordinary local block input, §6.9.11) with each key and value of the chain
	from me on, newest entry first."
	aBlock value: key value: value.
	next ifNotNil: [ :rest | rest keysAndValuesDo: aBlock ]
]

{ #category : #printing }
SharedCacheEntry >> printOn: aStream [
	aStream print: key; nextPutAll: '->'; print: value.
	next ifNotNil: [ :rest | aStream nextPutAll: ', '; print: rest ]
]
