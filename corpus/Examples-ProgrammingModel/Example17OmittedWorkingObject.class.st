"Example 17 of spec §33.6: explicit omission of a working object without retaining a hidden
reference (§19.5, §19.11.1, §19.11.6, §19.11.8, §18.1; ADR-019 L.3–L.4).

ExampleImporter imports a batch of key -> amount rows into an owned table and keeps the rows it
took in a working collection, an OrderedCollection; at a row without an amount it signals
ExampleImportFailure carrying the line, the row and that working collection. The failure's escape
schema declares the line (#scalar) and the row (#completedValue) as payload and omits the working
collection explicitly, with the reconstruction default nil (#omitting : { #workingRows : nil }).
The omission is part of the published contract (ExceptionEscapeSchema >> omissions): the schema
accounts for the stored field without exporting it (§19.11.1).

Inside the transaction the exception is the application's own object: a handler there reads
workingRows like any other field, handles the failure, and the transaction commits what was
imported (§18.1). Across the abort boundary the encoder never reads the omitted field (§19.11.6:
'The runtime does not inspect or retain an omitted field's contents'): the reconstruction is
typed, with the message text, the line and the row, and workingRows is nil, the declared default.
No slot of the reconstruction refers to the working collection. When the attempt allocated the
collection, it is discarded with the attempt (§19.5), and a collection of the heap afterwards finds
the reconstruction whole — the runtime asserts in debug builds that it clears no reference into
discarded storage (ADR-019 B.7). When the caller passed a collection of its own from before the
transaction — one the receiving domain could hold — the rollback empties it again and the
reconstruction does not point at it either: an omitted field is not a surviving reference. This
is how a failure describes itself without exporting a working object, a closure or a mutable
diagnostic graph, and without an unseen path back to it. See
docs/understand/programming-model/17-omitted-working-object.md."
Class {
	#name : #Example17OmittedWorkingObject,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixtures }
Example17OmittedWorkingObject >> batch [
	"Two good rows, then one without an amount."
	^ { #a -> 1. #b -> 2. #c -> nil }
]

{ #category : #fixtures }
Example17OmittedWorkingObject >> slotsOf: anObject [
	"Every named slot of anObject, by reflection (§28.1)."
	^ (1 to: anObject class allInstanceVariableNames size) collect: [ :index | anObject instVarAt: index ]
]

{ #category : #examples }
Example17OmittedWorkingObject >> testTheWorkingObjectIsOmittedAtTheBoundary [
	<conforms: 'E-33.6-17'>
	| table caught |
	table := Dictionary new.
	caught := [ Transaction atomic: [ ExampleImporter import: self batch into: table ] ]
		on: ExampleImportFailure
		do: [ :e | e return: e ].
	"The schema publishes the omission and its default."
	self assert: ((ExceptionEscapeSchema for: ExampleImportFailure) omissions includes: { #workingRows. nil }).
	"Typed reconstruction: the class and the declared payload."
	self assert: ExampleImportFailure equals: caught class.
	self assert: 'a row without an amount' equals: caught messageText.
	self assert: 3 equals: caught line.
	self assert: #c -> nil equals: caught row.
	"The working object stayed behind: the declared default, and the abort undid the import."
	self assert: caught workingRows isNil.
	self assert: table isEmpty.
	"Nothing refers into the discarded attempt: after a collection the reconstruction is whole."
	RuntimeDiagnostics collectGarbage.
	self assert: 3 equals: caught line.
	self assert: #c -> nil equals: caught row.
	self assert: caught workingRows isNil
]

{ #category : #examples }
Example17OmittedWorkingObject >> testACallersWorkingObjectIsNotRetained [
	<conforms: 'E-33.6-17'>
	| table rows caught |
	table := Dictionary new.
	rows := OrderedCollection new.
	caught := [ Transaction atomic: [ ExampleImporter import: self batch into: table working: rows ] ]
		on: ExampleImportFailure
		do: [ :e | e return: e ].
	self assert: ExampleImportFailure equals: caught class.
	self assert: caught workingRows isNil.
	"The collection survives — it is the caller's, from before the transaction — emptied again by
	the rollback, and no slot of the reconstruction refers to it."
	self assert: rows isEmpty.
	self assert: ((self slotsOf: caught) noneSatisfy: [ :each | each == rows ]).
	self assert: table isEmpty
]

{ #category : #examples }
Example17OmittedWorkingObject >> testInsideItsTransactionTheFailureKeepsItsWorkingObject [
	<conforms: 'E-33.6-17'>
	| table imported |
	table := Dictionary new.
	imported := Transaction atomic: [
		[ ExampleImporter import: self batch into: table ]
			on: ExampleImportFailure
			do: [ :e | e return: (e workingRows collect: [ :each | each key ]) asArray ] ].
	"A handler inside the failing domain saw the working rows; handling did not abort (§18.1), so
	the transaction committed the rows imported before the failure."
	self assert: #(#a #b) asArray equals: imported.
	self assert: 2 equals: table size.
	self assert: 2 equals: (table at: #b)
]
