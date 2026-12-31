"A hash table whose keys are the same only if they are one object.
Ported from Core/SomIdentityDictionary.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomIdentityDictionary,
	#superclass : #SomDictionary,
	#category : 'AWFY-Core'
}

{ #category : #private }
SomIdentityDictionary >> newEntry: key value: value hash: hash [
	^ SomDictIdEntry new initialize: hash key: key value: value next: nil
]
