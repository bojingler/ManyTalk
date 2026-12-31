"What became of an insertion: a new node, or the value that stood at the key before.
Ported from CD/InsertResult.som of ""Are We Fast Yet"" (Purdue University, Apple Inc.; BSD; LICENSES.md)."
Class {
	#name : #CdInsertResult,
	#superclass : #IdentityObject,
	#instVars : [ #isNewEntry, #newNode, #oldValue ],
	#category : 'AWFY-CD'
}

{ #category : #initialization }
CdInsertResult >> initialize: aBoolean node: aNode value: anObject [
	isNewEntry := aBoolean.
	newNode := aNode.
	oldValue := anObject
]

{ #category : #accessing }
CdInsertResult >> isNewEntry [
	^ isNewEntry
]

{ #category : #accessing }
CdInsertResult >> newNode [
	^ newNode
]

{ #category : #accessing }
CdInsertResult >> oldValue [
	^ oldValue
]
