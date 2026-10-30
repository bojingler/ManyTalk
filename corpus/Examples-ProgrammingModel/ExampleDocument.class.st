"Fixture of ExampleForgettingRegistry (ADR-023 E.1): a document the program opens and works on,
an identity object whose lifetime its holders decide — the program's own variables and
structures —, never the registry that lists it (ExampleOpenDocuments)."
Class {
	#name : #ExampleDocument,
	#superclass : #IdentityObject,
	#instVars : [ 'title' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleDocument class >> titled: aString [
	^ self new setTitle: aString
]

{ #category : #initialization }
ExampleDocument >> setTitle: aString [
	title := aString
]

{ #category : #accessing }
ExampleDocument >> title [
	^ title
]

{ #category : #printing }
ExampleDocument >> printOn: aStream [
	aStream nextPutAll: 'a document '; print: title
]
