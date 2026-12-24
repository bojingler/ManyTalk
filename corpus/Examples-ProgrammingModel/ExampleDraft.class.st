"The fixture of example 45: a document draft, an ordinary identity object with a title, its lines
and the archive that lists every draft of the document. Its copying hook, postCopy, enters the copy
in the archive, gives it lines of its own, and refuses a draft without any."
Class {
	#name : #ExampleDraft,
	#superclass : #IdentityObject,
	#instVars : [ 'title', 'lines', 'archive' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleDraft class >> title: aString archive: aCollection [
	"A draft without lines, not entered in aCollection."
	^ self new setTitle: aString archive: aCollection
]

{ #category : #initialization }
ExampleDraft >> setTitle: aString archive: aCollection [
	title := aString.
	lines := OrderedCollection new.
	archive := aCollection
]

{ #category : #accessing }
ExampleDraft >> title [
	^ title
]

{ #category : #accessing }
ExampleDraft >> title: aString [
	title := aString
]

{ #category : #accessing }
ExampleDraft >> lines [
	^ lines
]

{ #category : #copying }
ExampleDraft >> postCopy [
	"The copy exists already, complete, when it is sent me."
	archive add: self.
	lines := lines copy.
	lines isEmpty ifTrue: [ ^ self error: 'a draft without lines is not copied' ].
	^ self
]
