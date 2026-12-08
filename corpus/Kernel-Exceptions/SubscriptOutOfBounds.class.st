"I am signalled by an indexed access (at:, at:put:, basicAt:, instVarAt:, tempAt:) whose index is not an Integer between 1 and the receiver's size."
Class {
	#name : #SubscriptOutOfBounds,
	#superclass : #Error,
	#instVars : [ 'index' ],
	#escapeSchema : { #tag : #SubscriptOutOfBounds, #delivery : #typed, #fields : { #messageText : #immutableText, #index : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #signalling }
SubscriptOutOfBounds class >> signalFor: anIndex [
	^ self new setIndex: anIndex; signal
]

{ #category : #initialization }
SubscriptOutOfBounds >> setIndex: anIndex [
	index := anIndex
]

{ #category : #accessing }
SubscriptOutOfBounds >> index [
	^ index
]

{ #category : #accessing }
SubscriptOutOfBounds >> description [
	^ messageText ifNil: [ 'subscript out of bounds: ', index printString ]
]
