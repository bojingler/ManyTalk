"Fixture of DeepCopyTest: a part of a DeepCopyKeyFixture whose copy takes the key that its owner's copy has at that
moment."
Class {
	#name : #DeepCopyKeyReaderFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'owner', 'key' ],
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
DeepCopyKeyReaderFixture class >> of: anOwner [
	^ self new setOwner: anOwner key: anOwner key
]

{ #category : #accessing }
DeepCopyKeyReaderFixture >> key [
	^ key
]

{ #category : #initialization }
DeepCopyKeyReaderFixture >> setOwner: anOwner key: anObject [
	owner := anOwner.
	key := anObject
]

{ #category : #copying }
DeepCopyKeyReaderFixture >> deepCopyInto: copies [
	| copy |
	copy := super deepCopyInto: copies.
	copy setOwner: (copies at: owner) key: (copies at: owner) key.
	^ copy
]
