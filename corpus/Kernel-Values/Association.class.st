"I am a value pairing a key with a value: key -> value. Both fields take part in equality and
hashing; an identity object stored in either field contributes its identity, not its contents
(spec §1.4). Being a value I have no setters: a Dictionary replaces its associations instead of
mutating them."
Class {
	#name : #Association,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #key, #value ],
	#equalityKey : [ #key, #value ],
	#category : 'Kernel-Values'
}

{ #category : #'instance creation' }
Association class >> key: aKey value: aValue [
	^ self basicNew setKey: aKey value: aValue; complete
]

{ #category : #accessing }
Association >> key [
	^ key
]

{ #category : #accessing }
Association >> value [
	^ value
]

{ #category : #initialization }
Association >> setKey: aKey value: aValue [
	key := aKey.
	value := aValue
]

{ #category : #printing }
Association >> printOn: aStream [
	aStream print: key; nextPutAll: ' -> '; print: value
]
