"I am the abstract superclass of the fixed-size identity collections whose elements live in
indexed slots: the size is fixed at creation and add: is not available. Instances are created
with new:, with:... and withAll:."
Class {
	#name : #ArrayedCollection,
	#superclass : #SequenceableCollection,
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
ArrayedCollection class >> new [
	^ self new: 0
]

{ #category : #'instance creation' }
ArrayedCollection class >> new: anInteger [
	^ self basicNew: anInteger
]

{ #category : #'instance creation' }
ArrayedCollection class >> new: anInteger withAll: anObject [
	"A new instance of size anInteger holding anObject at every index (Pharo's and
	VisualWorks')."
	^ (self new: anInteger) atAllPut: anObject; yourself
]

{ #category : #'instance creation' }
ArrayedCollection class >> with: anObject [
	^ (self new: 1) at: 1 put: anObject; yourself
]

{ #category : #'instance creation' }
ArrayedCollection class >> with: firstObject with: secondObject [
	^ (self new: 2) at: 1 put: firstObject; at: 2 put: secondObject; yourself
]

{ #category : #'instance creation' }
ArrayedCollection class >> with: firstObject with: secondObject with: thirdObject [
	^ (self new: 3) at: 1 put: firstObject; at: 2 put: secondObject; at: 3 put: thirdObject; yourself
]

{ #category : #'instance creation' }
ArrayedCollection class >> with: firstObject with: secondObject with: thirdObject with: fourthObject [
	^ (self new: 4) at: 1 put: firstObject; at: 2 put: secondObject; at: 3 put: thirdObject; at: 4 put: fourthObject; yourself
]

{ #category : #'instance creation' }
ArrayedCollection class >> with: firstObject with: secondObject with: thirdObject with: fourthObject with: fifthObject [
	^ (self new: 5) at: 1 put: firstObject; at: 2 put: secondObject; at: 3 put: thirdObject; at: 4 put: fourthObject; at: 5 put: fifthObject; yourself
]

{ #category : #'instance creation' }
ArrayedCollection class >> with: firstObject with: secondObject with: thirdObject with: fourthObject with: fifthObject with: sixthObject [
	^ (self new: 6) at: 1 put: firstObject; at: 2 put: secondObject; at: 3 put: thirdObject; at: 4 put: fourthObject; at: 5 put: fifthObject; at: 6 put: sixthObject; yourself
]

{ #category : #'instance creation' }
ArrayedCollection class >> withAll: aCollection [
	| result var index |
	result := self new: aCollection size.
	index := 0.
	aCollection do: [ :each | result at: (index := index + 1) put: each ].
	^ result
]

{ #category : #accessing }
ArrayedCollection >> size [
	^ self basicSize
]

{ #category : #adding }
ArrayedCollection >> add: anObject [
	^ self shouldNotImplement
]

{ #category : #removing }
ArrayedCollection >> remove: anObject ifAbsent: aBlock [
	^ self shouldNotImplement
]
