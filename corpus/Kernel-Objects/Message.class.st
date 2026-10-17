"I describe a message that was sent: a selector and its arguments. The interpreter creates me
for doesNotUnderstand: and MessageNotUnderstood carries me as its payload (omitted from the
escape schema, because the arguments may be arbitrary working objects)."
Class {
	#name : #Message,
	#superclass : #IdentityObject,
	#instVars : [ 'selector', 'arguments' ],
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
Message class >> selector: aSymbol arguments: anArray [
	^ self new setSelector: aSymbol arguments: anArray
]

{ #category : #accessing }
Message >> selector [
	^ selector
]

{ #category : #accessing }
Message >> arguments [
	^ arguments
]

{ #category : #accessing }
Message >> numArgs [
	^ arguments size
]

{ #category : #sending }
Message >> sendTo: anObject [
	^ anObject perform: selector withArguments: arguments
]

{ #category : #initialization }
Message >> setSelector: aSymbol arguments: anArray [
	selector := aSymbol.
	arguments := anArray
]

{ #category : #printing }
Message >> printOn: aStream [
	aStream nextPutAll: selector.
	arguments do: [ :each | aStream space; print: each ]
]
