"I am signalled by a keyed access (Dictionary at:, removeKey:, Smalltalk at:, compiledMethodAt:) for a key that is not present."
Class {
	#name : #KeyNotFound,
	#superclass : #Error,
	#instVars : [ 'key' ],
	#escapeSchema : { #tag : #KeyNotFound, #delivery : #typed, #fields : { #messageText : #immutableText, #key : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #signalling }
KeyNotFound class >> signalFor: aKey [
	^ self new setKey: aKey; signal
]

{ #category : #initialization }
KeyNotFound >> setKey: aKey [
	key := aKey
]

{ #category : #accessing }
KeyNotFound >> key [
	^ key
]

{ #category : #accessing }
KeyNotFound >> description [
	^ messageText ifNil: [ 'key not found: ', key printString ]
]
