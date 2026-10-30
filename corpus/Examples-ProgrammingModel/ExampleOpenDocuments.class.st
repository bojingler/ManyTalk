"Fixture of ExampleForgettingRegistry (ADR-023 E.1, E.2): a registry of the documents a process
has open, which forgets them. It opens a document (open:) and keeps it in a WeakIdentitySet — an
entry about an identity object whose lifetime its other holders decide, and whose loss once
nothing else holds the document is invisible through the registry's protocol, its count and
enumeration aside —, so listing the open documents (titles, size) never keeps one alive: a
document the program dropped is gone from the registry after a collection, with no message to
the registry and nothing finalized (Companion §1.4). It lives in the opening process's own state,
where weakness works; bound in class-side state it would live in region 0 and, in M8, hold
strongly (E.2)."
Class {
	#name : #ExampleOpenDocuments,
	#superclass : #IdentityObject,
	#instVars : [ 'documents' ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleOpenDocuments class >> new [
	^ self basicNew setDocuments
]

{ #category : #initialization }
ExampleOpenDocuments >> setDocuments [
	documents := WeakIdentitySet new
]

{ #category : #opening }
ExampleOpenDocuments >> open: aTitle [
	"A fresh document titled aTitle, registered and answered: the caller holds it as long as it
	works on it."
	^ documents add: (ExampleDocument titled: aTitle)
]

{ #category : #accessing }
ExampleOpenDocuments >> titles [
	"The titles of the documents still open — held by something else — sorted: a strong snapshot
	(ADR-023 A.4 item 4)."
	^ (documents asArray collect: [ :each | each title ]) sorted
]

{ #category : #accessing }
ExampleOpenDocuments >> size [
	"How many documents are open now; one counted may be gone at any later collection."
	^ documents size
]
