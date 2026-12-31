"An entry of a SomDictionary, with the next one of its bucket.
Ported from Core/DictEntry.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #SomDictEntry,
	#superclass : #IdentityObject,
	#instVars : [ #hash, #key, #value, #next ],
	#category : 'AWFY-Core'
}

{ #category : #initialization }
SomDictEntry >> initialize: aHash key: aKey value: aValue next: anEntry [
	hash := aHash.
	key := aKey.
	value := aValue.
	next := anEntry
]

{ #category : #testing }
SomDictEntry >> match: aHash key: aKey [
	^ hash = aHash and: [ key = aKey ]
]

{ #category : #accessing }
SomDictEntry >> hash [
	^ hash
]

{ #category : #accessing }
SomDictEntry >> key [
	^ key
]

{ #category : #accessing }
SomDictEntry >> value [
	^ value
]

{ #category : #accessing }
SomDictEntry >> value: aValue [
	value := aValue
]

{ #category : #accessing }
SomDictEntry >> next [
	^ next
]

{ #category : #accessing }
SomDictEntry >> next: anEntry [
	next := anEntry
]
