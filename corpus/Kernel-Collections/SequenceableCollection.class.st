"I am the abstract superclass of the identity collections whose elements are ordered and
addressed by an Integer index from 1 to size: at:, at:put: and size are the subclass's
responsibility, everything else is derived. Two sequenceable collections of the same class are
= when their elements are pairwise =; this is additional identity-branch equality (spec §1.1)
and does not change allocation identity."
Class {
	#name : #SequenceableCollection,
	#superclass : #Collection,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
SequenceableCollection >> at: index [
	self subclassResponsibility
]

{ #category : #accessing }
SequenceableCollection >> at: index put: anObject [
	self subclassResponsibility
]

{ #category : #accessing }
SequenceableCollection >> first [
	^ self at: 1
]

{ #category : #accessing }
SequenceableCollection >> last [
	^ self at: self size
]

{ #category : #accessing }
SequenceableCollection >> allButFirst [
	^ self copyFrom: 2 to: self size
]

{ #category : #accessing }
SequenceableCollection >> allButLast [
	^ self copyFrom: 1 to: self size - 1
]

{ #category : #accessing }
SequenceableCollection >> indexOf: anObject [
	^ self indexOf: anObject ifAbsent: [ 0 ]
]

{ #category : #accessing }
SequenceableCollection >> indexOf: anObject ifAbsent: aBlock [
	1 to: self size do: [ :index | (self at: index) = anObject ifTrue: [ ^ index ] ].
	^ aBlock value
]

{ #category : #comparing }
SequenceableCollection >> = aCollection [
	self class == aCollection class ifFalse: [ ^ false ].
	self size = aCollection size ifFalse: [ ^ false ].
	1 to: self size do: [ :index | (self at: index) = (aCollection at: index) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
SequenceableCollection >> hash [
	| hash |
	hash := self class name hash.
	1 to: (self size min: 8) do: [ :index | hash := (hash bitXor: (self at: index) hash) * 31 bitAnd: 16r3FFFFFFF ].
	^ hash
]

{ #category : #enumerating }
SequenceableCollection >> do: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> doWithIndex: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) value: index ]
]

{ #category : #enumerating }
SequenceableCollection >> withIndexDo: aBlock [
	^ self doWithIndex: aBlock
]

{ #category : #enumerating }
SequenceableCollection >> keysAndValuesDo: aBlock [
	1 to: self size do: [ :index | aBlock value: index value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> reverseDo: aBlock [
	self size to: 1 by: -1 do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> collect: aBlock [
	| result |
	result := self species new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index)) ].
	^ result
]

{ #category : #enumerating }
SequenceableCollection >> select: aBlock [
	| selected |
	selected := OrderedCollection new.
	self do: [ :each | (aBlock value: each) ifTrue: [ selected add: each ] ].
	^ self species withAll: selected
]

{ #category : #enumerating }
SequenceableCollection >> with: aCollection collect: aBlock [
	| result |
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	result := self species new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index) value: (aCollection at: index)) ].
	^ result
]

{ #category : #enumerating }
SequenceableCollection >> with: aCollection do: aBlock [
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	1 to: self size do: [ :index | aBlock value: (self at: index) value: (aCollection at: index) ]
]

{ #category : #testing }
SequenceableCollection >> includes: anObject [
	^ (self indexOf: anObject) > 0
]

{ #category : #testing }
SequenceableCollection >> isSequenceable [
	^ true
]

{ #category : #copying }
SequenceableCollection >> copyFrom: start to: stop [
	| result |
	result := self species new: (stop - start + 1 max: 0).
	result replaceFrom: 1 to: result size with: self startingAt: start.
	^ result
]

{ #category : #copying }
SequenceableCollection >> , aCollection [
	| result |
	result := self species new: self size + aCollection size.
	result replaceFrom: 1 to: self size with: self startingAt: 1.
	result replaceFrom: self size + 1 to: result size with: aCollection startingAt: 1.
	^ result
]

{ #category : #copying }
SequenceableCollection >> copyWith: anObject [
	^ self , (Array with: anObject)
]

{ #category : #copying }
SequenceableCollection >> reversed [
	| result size |
	size := self size.
	result := self species new: size.
	1 to: size do: [ :index | result at: index put: (self at: size + 1 - index) ].
	^ result
]

{ #category : #copying }
SequenceableCollection >> replaceFrom: start to: stop with: replacement startingAt: replacementStart [
	| offset |
	offset := replacementStart - start.
	start to: stop do: [ :index | self at: index put: (replacement at: index + offset) ]
]

{ #category : #accessing }
SequenceableCollection >> swap: firstIndex with: secondIndex [
	| temp |
	temp := self at: firstIndex.
	self at: firstIndex put: (self at: secondIndex).
	self at: secondIndex put: temp
]

{ #category : #converting }
SequenceableCollection >> readStream [
	^ ReadStream on: self
]
