"Where in an AwfyJsonObject a name stands: 32 places, chosen by the length of the name.
Ported from Json/HashIndexTable.som of ""Are We Fast Yet"", based on the Java library minimal-json: Copyright (c) 2013, 2014
EclipseSource (MIT; LICENSES.md)."
Class {
	#name : #AwfyJsonHashIndexTable,
	#superclass : #IdentityObject,
	#instVars : [ #hashTable ],
	#category : 'AWFY-Json'
}

{ #category : #initialization }
AwfyJsonHashIndexTable >> initialize [
	hashTable := Array new: 32 withAll: 0
]

{ #category : #accessing }
AwfyJsonHashIndexTable >> at: name put: index [
	| slot |
	slot := self hashSlotFor: name.
	index < 255
		ifTrue: [ hashTable at: slot put: index + 1 ]
		ifFalse: [ hashTable at: slot put: 0 ]
]

{ #category : #accessing }
AwfyJsonHashIndexTable >> at: name [
	"Answer the index of name, or -1 if its place is empty."
	| slot |
	slot := self hashSlotFor: name.
	^ ((hashTable at: slot) bitAnd: 255) - 1
]

{ #category : #private }
AwfyJsonHashIndexTable >> stringHash: aString [
	"Not a good hash, but one that every language can compute."
	^ aString size * 1402589
]

{ #category : #private }
AwfyJsonHashIndexTable >> hashSlotFor: aString [
	^ ((self stringHash: aString) bitAnd: hashTable size - 1) + 1
]
