"Fixture of example 17 (§33.6 item 17): the failure of ExampleImporter. It carries the line and
the row that failed, which its escape schema declares as payload (#scalar, #completedValue), and
the working object of the import — the rows taken so far, an OrderedCollection — which the schema
omits explicitly with the reconstruction default nil (#omitting : { #workingRows : nil }; §19.11.1,
§19.11.6). Inside its own domain a handler reads workingRows like any field; across an abort
boundary the encoder never reads it, the typed reconstruction installs nil, and no reference to
the working object survives (§19.11.6: omission 'does not authorize a hidden reference')."
Class {
	#name : #ExampleImportFailure,
	#superclass : #Error,
	#instVars : [ 'line', 'row', 'workingRows' ],
	#escapeSchema : { #tag : #ExampleImportFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #line : #scalar, #row : #completedValue }, #omitting : { #signalContext : nil, #workingRows : nil } },
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleImportFailure class >> line: anInteger row: anAssociation working: aCollection [
	^ self new setLine: anInteger row: anAssociation working: aCollection
]

{ #category : #initialization }
ExampleImportFailure >> setLine: anInteger row: anAssociation working: aCollection [
	line := anInteger.
	row := anAssociation.
	workingRows := aCollection
]

{ #category : #accessing }
ExampleImportFailure >> line [
	"The position of the row that failed in its batch."
	^ line
]

{ #category : #accessing }
ExampleImportFailure >> row [
	"The row that failed, a key -> amount Association (a value)."
	^ row
]

{ #category : #accessing }
ExampleImportFailure >> workingRows [
	"The rows imported before the failure — the importer's working collection — inside the
	failing domain; nil, the declared default, in a reconstruction beyond an abort boundary."
	^ workingRows
]
