"A fixture of SentenceTest's subclasses: class variables of each form."
Class {
	#name : #SentenceBindings,
	#superclass : #IdentityObject,
	#classVars : [ 'dynamic Dyn := 0', 'local Loc := 1', 'local Fresh := [ 1 ]', 'var Cell' ],
	#category : 'Conformance-Sentences'
}

{ #category : #accessing }
SentenceBindings class >> initialize [
	Cell := 0
]

{ #category : #accessing }
SentenceBindings class >> dyn [
	^ Dyn
]

{ #category : #accessing }
SentenceBindings class >> dyn: x during: aBlock [
	^ Dyn value: x during: aBlock
]

{ #category : #accessing }
SentenceBindings class >> loc [
	^ Loc
]

{ #category : #accessing }
SentenceBindings class >> loc: x [
	Loc := x
]

{ #category : #accessing }
SentenceBindings class >> fresh [
	^ Fresh
]

{ #category : #accessing }
SentenceBindings class >> fresh: x [
	Fresh := x
]

{ #category : #accessing }
SentenceBindings class >> cell [
	^ Cell
]

{ #category : #accessing }
SentenceBindings class >> cell: x [
	Cell := x
]
