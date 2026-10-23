"Fixture of example 17 (§33.6 item 17): imports a batch of key -> amount rows into an owned table,
keeping the rows it took in a working collection, and signals ExampleImportFailure — carrying the
line, the row and that working collection — at the first row without an amount. Run inside
Transaction atomic:, a failed import leaves the table as it was. Class-side methods only."
Class {
	#name : #ExampleImporter,
	#superclass : #IdentityObject,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #importing }
ExampleImporter class >> import: aBatch into: aTable [
	"Import aBatch into aTable with a fresh working collection; answer how many rows were taken."
	^ self import: aBatch into: aTable working: OrderedCollection new
]

{ #category : #importing }
ExampleImporter class >> import: aBatch into: aTable working: aCollection [
	"Store each row of aBatch, a sequence of key -> amount Associations, into aTable (an owned
	Dictionary) and add it to aCollection, the working collection; answer how many rows were
	taken. A row whose amount is nil signals ExampleImportFailure with its line, the row and
	aCollection as it stands."
	aBatch doWithIndex: [ :row :line |
		row value isNil ifTrue: [
			^ (ExampleImportFailure line: line row: row working: aCollection) signal: 'a row without an amount' ].
		aTable at: row key put: row value.
		aCollection add: row ].
	^ aCollection size
]
