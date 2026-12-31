"A key of a CdRedBlackTree with its value, as forEach: hands them out.
Ported from CD/RbtEntry.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdRbtEntry,
	#superclass : #IdentityObject,
	#instVars : [ #key, #value ],
	#category : 'AWFY-CD'
}

{ #category : #initialization }
CdRbtEntry >> initialize: aKey value: aValue [
	key := aKey.
	value := aValue
]

{ #category : #accessing }
CdRbtEntry >> key [
	^ key
]

{ #category : #accessing }
CdRbtEntry >> value [
	^ value
]
