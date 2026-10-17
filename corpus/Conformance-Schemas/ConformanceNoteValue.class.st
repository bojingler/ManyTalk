"Fixture (F-34.3-179): a value with a key field and a non-key field (note). Carried as a
#completedValue payload it survives a boundary with its complete representation (§19.3): the
reconstruction's note is the same value, non-key field included."
Class {
	#name : #ConformanceNoteValue,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #note ],
	#equalityKey : [ #key ],
	#category : 'Conformance-Schemas'
}

{ #category : #'instance creation' }
ConformanceNoteValue class >> key: anInteger note: aString [
	^ self basicNew setKey: anInteger note: aString; complete
]

{ #category : #initialization }
ConformanceNoteValue >> setKey: anInteger note: aString [
	key := anInteger.
	note := aString
]

{ #category : #accessing }
ConformanceNoteValue >> key [
	^ key
]

{ #category : #accessing }
ConformanceNoteValue >> note [
	^ note
]
