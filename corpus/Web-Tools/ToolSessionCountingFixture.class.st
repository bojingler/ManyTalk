"Fixture of ToolSessionTest's listing test (slice WS-K46; ADR-021 C.5's amendment): a ToolSession that counts what code.classes and code.packages visit — the classes it reads an entry from (classEntry:version:), the retired versions' rows it makes an entry of without reading their classes (retiredEntryOf:) and its walks of every linked class (linkedClasses) —, so that the test tells by counting, never by time, that a listing visits a package's live classes alone however many retired versions the package has."
Class {
	#name : #ToolSessionCountingFixture,
	#superclass : #ToolSession,
	#instVars : [ 'read', 'rows', 'walks', 'rendered' ],
	#category : 'Web-Tools'
}

{ #category : #counting }
ToolSessionCountingFixture >> classEntry: aClass version: anInteger [
	"Count aClass among the classes read."
	self read add: aClass.
	^ super classEntry: aClass version: anInteger
]

{ #category : #counting }
ToolSessionCountingFixture >> retiredEntryOf: aRow [
	"Count a retired version's row."
	rows := self rows + 1.
	^ super retiredEntryOf: aRow
]

{ #category : #counting }
ToolSessionCountingFixture >> tonelFileOf: aClass [
	"Count a class rendered for an export."
	rendered := self rendered + 1.
	^ super tonelFileOf: aClass
]

{ #category : #accessing }
ToolSessionCountingFixture >> rendered [
	"How many classes were rendered for an export."
	^ rendered == nil ifTrue: [ 0 ] ifFalse: [ rendered ]
]

{ #category : #counting }
ToolSessionCountingFixture >> linkedClasses [
	"Count a walk of every linked class."
	walks := self walks + 1.
	^ super linkedClasses
]

{ #category : #accessing }
ToolSessionCountingFixture >> read [
	"The classes read an entry from, in order."
	read == nil ifTrue: [ read := OrderedCollection new ].
	^ read
]

{ #category : #accessing }
ToolSessionCountingFixture >> rows [
	"How many retired versions' rows were made entries of."
	^ rows == nil ifTrue: [ 0 ] ifFalse: [ rows ]
]

{ #category : #accessing }
ToolSessionCountingFixture >> walks [
	"How many walks of every linked class were made."
	^ walks == nil ifTrue: [ 0 ] ifFalse: [ walks ]
]

{ #category : #accessing }
ToolSessionCountingFixture >> forget [
	"Start the counts again."
	read := nil.
	rows := nil.
	walks := nil.
	rendered := nil
]
