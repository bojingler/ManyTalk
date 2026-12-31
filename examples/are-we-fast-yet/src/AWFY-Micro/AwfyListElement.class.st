"An element of a list of List: a number, and the next element or nil.
Ported from ListElement.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfyListElement,
	#superclass : #IdentityObject,
	#instVars : [ #val, #next ],
	#category : 'AWFY-Micro'
}

{ #category : #initialization }
AwfyListElement >> initialize: aNumber with: anElement [
	val := aNumber.
	next := anElement
]

{ #category : #accessing }
AwfyListElement >> next [
	^ next
]

{ #category : #accessing }
AwfyListElement >> length [
	^ next isNil ifTrue: [ 1 ] ifFalse: [ 1 + next length ]
]

{ #category : #accessing }
AwfyListElement >> sum [
	^ next isNil ifTrue: [ val ] ifFalse: [ val + next sum ]
]
