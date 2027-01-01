"Fixture of CollectionEqualityTest: equal to one of my class with the same number, and counting in a
slot how often my hash and my = were asked."
Class {
	#name : #HashNotingFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'number', 'asked' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
HashNotingFixture class >> number: anInteger [
	^ self new setNumber: anInteger; yourself
]

{ #category : #accessing }
HashNotingFixture >> number [
	^ number
]

{ #category : #accessing }
HashNotingFixture >> asked [
	^ asked
]

{ #category : #comparing }
HashNotingFixture >> = anObject [
	asked := asked + 1.
	^ self class == anObject class and: [ number = anObject number ]
]

{ #category : #comparing }
HashNotingFixture >> hash [
	asked := asked + 1.
	^ number hash
]

{ #category : #initialization }
HashNotingFixture >> setNumber: anInteger [
	number := anInteger.
	asked := 0
]
