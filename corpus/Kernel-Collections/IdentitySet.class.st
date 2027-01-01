"I am a Set whose members are distinct by identity (== and identityHash). For values identity
and equality coincide (spec §1.1), so I differ from Set only for identity objects whose class
defines additional equality. Two of us are equal when we hold the same objects; I am not equal to a
Set, whatever it holds, as an IdentityDictionary is not to a Dictionary."
Class {
	#name : #IdentitySet,
	#superclass : #Set,
	#category : 'Kernel-Collections'
}

{ #category : #private }
IdentitySet >> hashOf: anObject [
	^ anObject identityHash
]

{ #category : #private }
IdentitySet >> keysMatch: anObject with: anotherObject [
	^ anObject == anotherObject
]

{ #category : #converting }
IdentitySet >> asIdentitySet [
	^ self
]
