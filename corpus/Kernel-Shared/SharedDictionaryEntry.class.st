"I am one entry of a SharedDictionary bucket chain (ADR-011 H.2): a value holding a key, its
value and the next entry of the chain, or nil at the end. A whole chain is one immutable value,
so the writer publishes a changed chain into its bucket cell with one linearizable write and a
reader that reads the cell sees a complete chain, never a half-updated one (spec §4.14.2) —
the reason the dictionary chains instead of probing across cells. All three fields are my
equality key. withKey:value: and withoutKey: are pure: they answer new chains and change nothing.
Being a value I cross boundaries with the storage, provided my key and value do (the cell write
validates the chain, F-34.3-017)."
Class {
	#name : #SharedDictionaryEntry,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #value, #next ],
	#category : 'Kernel-Shared'
}

{ #category : #'instance creation' }
SharedDictionaryEntry class >> key: aKey value: aValue next: anEntryOrNil [
	^ self basicNew setKey: aKey value: aValue next: anEntryOrNil; complete
]

{ #category : #initialization }
SharedDictionaryEntry >> setKey: aKey value: aValue next: anEntryOrNil [
	key := aKey.
	value := aValue.
	next := anEntryOrNil
]

{ #category : #accessing }
SharedDictionaryEntry >> key [
	^ key
]

{ #category : #accessing }
SharedDictionaryEntry >> value [
	^ value
]

{ #category : #accessing }
SharedDictionaryEntry >> next [
	"The rest of the chain, or nil."
	^ next
]

{ #category : #accessing }
SharedDictionaryEntry >> size [
	"The number of entries in the chain from me on. Pure."
	^ 1 + (next ifNil: [ 0 ] ifNotNil: [ :rest | rest size ])
]

{ #category : #accessing }
SharedDictionaryEntry >> valueAt: aKey ifAbsent: aBlock [
	"The value bound to aKey (by =) in the chain from me on, or the value of aBlock. Pure."
	key = aKey ifTrue: [ ^ value ].
	^ next ifNil: [ aBlock value ] ifNotNil: [ :rest | rest valueAt: aKey ifAbsent: aBlock ]
]

{ #category : #testing }
SharedDictionaryEntry >> includesKey: aKey [
	key = aKey ifTrue: [ ^ true ].
	^ next notNil and: [ next includesKey: aKey ]
]

{ #category : #converting }
SharedDictionaryEntry >> withKey: aKey value: aValue [
	"A chain like the receiver's with aKey, which must be present, bound to aValue in place.
	Pure: the receiver is unchanged."
	key = aKey ifTrue: [ ^ self class key: key value: aValue next: next ].
	^ self class key: key value: value next: (next ifNil: [ nil ] ifNotNil: [ :rest | rest withKey: aKey value: aValue ])
]

{ #category : #converting }
SharedDictionaryEntry >> withoutKey: aKey [
	"A chain like the receiver's without the entry of aKey, or nil when nothing remains. Pure."
	key = aKey ifTrue: [ ^ next ].
	^ self class key: key value: value next: (next ifNil: [ nil ] ifNotNil: [ :rest | rest withoutKey: aKey ])
]

{ #category : #enumerating }
SharedDictionaryEntry >> keysAndValuesDo: aBlock [
	"Evaluate aBlock (ordinary local block input, §6.9.11) with each key and value of the
	chain from me on, newest entry first."
	aBlock value: key value: value.
	next ifNotNil: [ :rest | rest keysAndValuesDo: aBlock ]
]

{ #category : #printing }
SharedDictionaryEntry >> printOn: aStream [
	aStream print: key; nextPutAll: '->'; print: value.
	next ifNotNil: [ :rest | aStream nextPutAll: ', '; print: rest ]
]
