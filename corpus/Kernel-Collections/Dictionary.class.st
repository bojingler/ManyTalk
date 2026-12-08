"I map keys to values; keys are distinct by = and hash. Each slot holds an Association, which is
a value (Kernel-Values), so updating a key replaces its association rather than mutating it; the
associations handed out by associationsDo: therefore stay valid snapshots. Enumeration with do:
visits the values. at: signals KeyNotFound for a missing key. collect: answers a dictionary
with my keys, each at the block's value for its value (ANSI and Pharo; D174 (5)); addAll: and
withAll: take a dictionary, whose keys and values they store, or a collection of Associations.
flatCollect:, groupedBy: and union: work on the values, answering Arrays where a dictionary of
the results would have no keys; intersection: and difference: filter my entries by their values,
answering dictionaries, as select: and reject: do."
Class {
	#name : #Dictionary,
	#superclass : #HashedCollection,
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
Dictionary class >> withAll: aCollection [
	"A dictionary of aCollection's entries: a dictionary's at its keys (ANSI), or each Association
	of another collection at its key."
	^ (self new: aCollection size) addAll: aCollection; yourself
]

{ #category : #'instance creation' }
Dictionary class >> newFrom: aCollection [
	"A dictionary of aCollection's entries: a dictionary's, or its Associations (Pharo's)."
	^ self withAll: aCollection
]

{ #category : #private }
Dictionary >> storedKeyFor: key ifAbsent: aBlock [
	"The key I hold that is equal to key — which may be another object, 1 for 1.0 —, or the value of
	aBlock: Bag stores a count at the key it holds, so that an element keeps the form it was first
	added in."
	| slot |
	slot := array at: (self scanFor: key).
	^ slot isNil ifTrue: [ aBlock value ] ifFalse: [ slot key ]
]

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
Dictionary >> at: key ifPresent: presentBlock ifAbsent: absentBlock [
	"The value of presentBlock with the value at key, or of absentBlock when key is absent
	(Pharo's)."
	| slot |
	slot := array at: (self scanFor: key).
	^ slot isNil ifTrue: [ absentBlock value ] ifFalse: [ presentBlock value: slot value ]
]

{ #category : #accessing }
Dictionary >> keyAtValue: value [
	"A key whose value is = value, or nil when there is none (ANSI)."
	^ self keyAtValue: value ifAbsent: [ nil ]
]

{ #category : #accessing }
Dictionary >> keysSortedSafely [
	"My keys as a sorted Array, whatever their kinds (Pharo's): strings and symbols by <=, numbers
	by <=, two keys of one other class by their printStrings, keys of different classes by their
	classes' names."
	^ self keys sorted: [ :x :y |
		((x isString and: [ y isString ]) or: [ x isNumber and: [ y isNumber ] ])
			ifTrue: [ x <= y ]
			ifFalse: [
				x class == y class
					ifTrue: [ x printString <= y printString ]
					ifFalse: [ x class name <= y class name ] ] ]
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

{ #category : #adding }
Dictionary >> addAll: aCollection [
	"Store aCollection's entries, a dictionary's at its keys (ANSI), or each Association of
	another collection at its key; answer aCollection. A dictionary argument failed until slice
	WS-L1c: the inherited addAll: added its values, which are no Associations."
	aCollection isDictionary ifFalse: [ ^ super addAll: aCollection ].
	aCollection == self ifFalse: [
		aCollection keysAndValuesDo: [ :key :value | self at: key put: value ] ].
	^ aCollection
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
Dictionary >> removeAllKeys: keys [
	"Remove the entry of every key in keys (ANSI); KeyNotFound at the first absent one, the
	entries of the keys before it removed."
	keys do: [ :key | self removeKey: key ]
]

{ #category : #removing }
Dictionary >> removeAllKeys: keys ifAbsent: aBlock [
	"Remove the entry of every key in keys, evaluating aBlock for each absent one (ANSI)."
	keys do: [ :key | self removeKey: key ifAbsent: aBlock ]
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
	"A dictionary of my species with my keys, each at aBlock's value for its value (ANSI and
	Pharo; D174 (5): it answered an OrderedCollection of the values, which values collect:
	answers now)."
	| result |
	result := self species new: self size.
	self keysAndValuesDo: [ :key :value | result at: key put: (aBlock value: value) ].
	^ result
]

{ #category : #enumerating }
Dictionary >> flatCollect: aBlock [
	"The elements of the collections aBlock answers for my values, one level flattened, as an
	Array: a dictionary of them would have no keys."
	^ self values flatCollect: aBlock
]

{ #category : #enumerating }
Dictionary >> groupedBy: aBlock [
	"A Dictionary from each value aBlock answers for my values to the Array of the values it
	answered it for."
	^ self values groupedBy: aBlock
]

{ #category : #'set operations' }
Dictionary >> union: aCollection [
	"My values and then aCollection's elements, each once, as an Array: as flatCollect: and
	groupedBy:, a union of values (Pharo answers a Set of them), a dictionary of them having no keys
	for aCollection's elements. intersection: and difference: filter my entries instead."
	^ self values union: aCollection
]

{ #category : #'set operations' }
Dictionary >> intersection: aCollection [
	"A dictionary of my entries whose values aCollection includes, as select: answers them: a
	filter, as difference: is one through reject:, so that every entry keeps its key (slice
	WS-L1c)."
	^ self select: [ :each | aCollection includes: each ]
]

{ #category : #enumerating }
Dictionary >> keysAndValuesRemove: aBlock [
	"Remove every entry for whose key and value aBlock answers true (Pharo's)."
	| doomed |
	doomed := OrderedCollection new.
	self keysAndValuesDo: [ :key :value | (aBlock value: key value: value) ifTrue: [ doomed add: key ] ].
	doomed do: [ :key | self removeKey: key ]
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

{ #category : #converting }
Dictionary >> asDictionary [
	"Myself when I am a Dictionary, else a Dictionary of my entries."
	self class == Dictionary ifTrue: [ ^ self ].
	^ Dictionary new addAll: self; yourself
]

{ #category : #copying }
Dictionary >> deepCopyMembersInto: aDictionary in: copies [
	"Each key and value by its deep copy: the associations are values, so the entries are made
	afresh rather than copied."
	self keysAndValuesDo: [ :key :value |
		aDictionary at: (key deepCopyIn: copies) put: (value deepCopyIn: copies) ]
]

{ #category : #copying }
Dictionary >> keepsMembersInDeepCopy: copies [
	"Whether each of my keys and values is its own deep copy (HashedCollection >>
	deepCopySnapshotIn:)."
	self keysAndValuesDo: [ :key :value |
		((key deepCopyIn: copies) == key and: [ (value deepCopyIn: copies) == value ])
			ifFalse: [ ^ false ] ].
	^ true
]
