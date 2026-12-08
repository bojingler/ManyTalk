"I map keys to values; keys are distinct by = and hash. Each slot holds an Association, which is
a value (Kernel-Values), so updating a key replaces its association rather than mutating it; the
associations handed out by associationsDo: therefore stay valid snapshots. Enumeration with do:
visits the values. at: signals KeyNotFound for a missing key."
Class {
	#name : #Dictionary,
	#superclass : #HashedCollection,
	#category : 'Kernel-Collections'
}

{ #category : #private }
Dictionary >> keyOfSlot: anAssociation [
	^ anAssociation key
]

{ #category : #accessing }
Dictionary >> at: key [
	^ self at: key ifAbsent: [ KeyNotFound signalFor: key ]
]

{ #category : #accessing }
Dictionary >> at: key ifAbsent: aBlock [
	| slot |
	slot := array at: (self scanFor: key).
	^ slot isNil ifTrue: [ aBlock value ] ifFalse: [ slot value ]
]

{ #category : #accessing }
Dictionary >> at: key ifPresent: aBlock [
	| slot |
	slot := array at: (self scanFor: key).
	^ slot isNil ifTrue: [ nil ] ifFalse: [ aBlock value: slot value ]
]

{ #category : #accessing }
Dictionary >> at: key ifAbsentPut: aBlock [
	^ self at: key ifAbsent: [ self at: key put: aBlock value ]
]

{ #category : #accessing }
Dictionary >> at: key put: value [
	| index |
	index := self scanFor: key.
	(array at: index) isNil ifTrue: [ tally := tally + 1 ].
	array at: index put: (Association key: key value: value).
	self fullCheck.
	^ value
]

{ #category : #accessing }
Dictionary >> keys [
	| result |
	result := OrderedCollection new.
	self keysDo: [ :key | result add: key ].
	^ result asArray
]

{ #category : #accessing }
Dictionary >> values [
	| result |
	result := OrderedCollection new.
	self do: [ :value | result add: value ].
	^ result asArray
]

{ #category : #accessing }
Dictionary >> associations [
	| result |
	result := OrderedCollection new.
	self associationsDo: [ :each | result add: each ].
	^ result asArray
]

{ #category : #accessing }
Dictionary >> keyAtValue: value ifAbsent: aBlock [
	self keysAndValuesDo: [ :key :each | each = value ifTrue: [ ^ key ] ].
	^ aBlock value
]

{ #category : #adding }
Dictionary >> add: anAssociation [
	self at: anAssociation key put: anAssociation value.
	^ anAssociation
]

{ #category : #removing }
Dictionary >> removeKey: key [
	^ self removeKey: key ifAbsent: [ KeyNotFound signalFor: key ]
]

{ #category : #removing }
Dictionary >> removeKey: key ifAbsent: aBlock [
	| index slot |
	index := self scanFor: key.
	slot := array at: index.
	slot isNil ifTrue: [ ^ aBlock value ].
	self removeSlotAt: index.
	^ slot value
]

{ #category : #removing }
Dictionary >> remove: anObject ifAbsent: aBlock [
	^ self shouldNotImplement
]

{ #category : #comparing }
Dictionary >> = aDictionary [
	"Same class, same keys, = values (additional identity-branch equality, §1.1)."
	self class == aDictionary class ifFalse: [ ^ false ].
	self size = aDictionary size ifFalse: [ ^ false ].
	self keysAndValuesDo: [ :key :value |
		(aDictionary at: key ifAbsent: [ ^ false ]) = value ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
Dictionary >> hash [
	| var hash |
	hash := self size.
	self keysDo: [ :key | hash := hash bitXor: key hash ].
	^ hash bitAnd: 16r3FFFFFFF
]

{ #category : #testing }
Dictionary >> includesKey: key [
	^ (array at: (self scanFor: key)) notNil
]

{ #category : #testing }
Dictionary >> includes: value [
	self do: [ :each | each = value ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #enumerating }
Dictionary >> do: aBlock [
	self associationsDo: [ :each | aBlock value: each value ]
]

{ #category : #enumerating }
Dictionary >> keysDo: aBlock [
	self associationsDo: [ :each | aBlock value: each key ]
]

{ #category : #enumerating }
Dictionary >> valuesDo: aBlock [
	self do: aBlock
]

{ #category : #enumerating }
Dictionary >> associationsDo: aBlock [
	array do: [ :each | each ifNotNil: [ aBlock value: each ] ]
]

{ #category : #enumerating }
Dictionary >> keysAndValuesDo: aBlock [
	self associationsDo: [ :each | aBlock value: each key value: each value ]
]

{ #category : #enumerating }
Dictionary >> collect: aBlock [
	"An OrderedCollection of the results for the values."
	| result |
	result := OrderedCollection new.
	self do: [ :each | result add: (aBlock value: each) ].
	^ result
]

{ #category : #enumerating }
Dictionary >> select: aBlock [
	"A Dictionary of the entries whose value satisfies aBlock."
	| result |
	result := self species new.
	self keysAndValuesDo: [ :key :value | (aBlock value: value) ifTrue: [ result at: key put: value ] ].
	^ result
]

{ #category : #printing }
Dictionary >> printElementsOn: aStream [
	aStream nextPut: $(.
	self associationsDo: [ :each | aStream print: each ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]

{ #category : #enumerating }
Dictionary >> associationsDo: aBlock separatedBy: separatorBlock [
	| var first |
	first := true.
	self associationsDo: [ :each |
		first ifTrue: [ first := false ] ifFalse: [ separatorBlock value ].
		aBlock value: each ]
]

{ #category : #testing }
Dictionary >> isDictionary [
	^ true
]

{ #category : #copying }
Dictionary >> deepCopyMembersInto: aDictionary in: copies [
	"Each key and value by its deep copy: the associations are values, so the entries are made
	afresh rather than copied."
	self keysAndValuesDo: [ :key :value |
		aDictionary at: (key deepCopyIn: copies) put: (value deepCopyIn: copies) ]
]
