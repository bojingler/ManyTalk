"Fixture of DeepCopyTest: an object that is equal to another by its key, with a variable in front of the key and one behind
it. What hangs at either of them may ask for my hash, or look at my key, while I am copied."
Class {
	#name : #DeepCopyKeyFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'before', 'key', 'behind' ],
	#category : 'Kernel-Tests'
}

{ #category : #accessing }
DeepCopyKeyFixture >> before [
	^ before
]

{ #category : #accessing }
DeepCopyKeyFixture >> before: anObject [
	before := anObject
]

{ #category : #accessing }
DeepCopyKeyFixture >> behind [
	^ behind
]

{ #category : #accessing }
DeepCopyKeyFixture >> behind: anObject [
	behind := anObject
]

{ #category : #accessing }
DeepCopyKeyFixture >> key [
	^ key
]

{ #category : #accessing }
DeepCopyKeyFixture >> key: anObject [
	key := anObject
]

{ #category : #comparing }
DeepCopyKeyFixture >> = anObject [
	^ (Behavior classOf: anObject) == DeepCopyKeyFixture and: [ key == anObject key ]
]

{ #category : #comparing }
DeepCopyKeyFixture >> hash [
	^ key generation
]
