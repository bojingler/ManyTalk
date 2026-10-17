"I am a Dictionary whose keys are distinct by identity (== and identityHash). Symbols are values
and therefore identical exactly when equal, so I am the natural table for selector keys (Behavior
methodDictionary answers one)."
Class {
	#name : #IdentityDictionary,
	#superclass : #Dictionary,
	#category : 'Kernel-Collections'
}

{ #category : #private }
IdentityDictionary >> hashOf: anObject [
	^ anObject identityHash
]

{ #category : #private }
IdentityDictionary >> keysMatch: anObject with: anotherObject [
	^ anObject == anotherObject
]
