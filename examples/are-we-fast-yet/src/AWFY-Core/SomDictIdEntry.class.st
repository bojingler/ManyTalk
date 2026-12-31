"An entry of a SomIdentityDictionary.
Ported from Core/DictIdEntry.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomDictIdEntry,
	#superclass : #SomDictEntry,
	#category : 'AWFY-Core'
}

{ #category : #testing }
SomDictIdEntry >> match: aHash key: aKey [
	^ hash = aHash and: [ key == aKey ]
]
