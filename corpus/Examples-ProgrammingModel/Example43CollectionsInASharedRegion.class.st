"Example 43 of spec §33.6: parallelCollectTransfer: while a shared region is selected (§11.9.9), beside parallelCollect: under the same
selection and the same operation with a region of the invoker's own around it.

Both operations answer a collection, which lies where their invoker would allocate it:

- parallelCollectTransfer: hands each callback's unit over to the invoker alone. An object of a shared region may hold only what every process may use,
  so no collection there can hold such a unit. The operation is refused with BoundaryViolation before a callback runs;
- the callbacks of parallelCollect: allocate in the region themselves (§4.21.2), as with collect:. The collection and its elements are everybody's;
- with an OwnedRegion selected inside the selection of the shared one, the collection lies in that, and each unit is the invoker's.

See docs/understand/programming-model/43-collections-in-a-shared-region.md."
Class {
	#name : #Example43CollectionsInASharedRegion,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #support }
Example43CollectionsInASharedRegion class >> unitsNotingIn: aStorage [
	"Two callbacks, each of which builds an Array in a region of its own and hands it over. Each says first that it runs."
	^ #(1 2) parallelCollectTransfer: [ :i |
		aStorage at: i put: true.
		TransferResult build: [ Array with: i ] ]
]

{ #category : #examples }
Example43CollectionsInASharedRegion >> testUnitsNeedARegionOfTheInvokers [
	<conforms: 'E-33.6-43'>
	| shared ran parts workspace units kept |
	shared := SharedRegion create.
	ran := SharedStorage size: 2 initial: false.
	"Refused, and no callback has run."
	self
		assert: #BoundaryViolation
		equals: (ExampleFault of: [ shared allocateDuring: [ Example43CollectionsInASharedRegion unitsNotingIn: ran ] ]).
	self deny: ((ran at: 1) or: [ ran at: 2 ]).
	"parallelCollect: under the same selection: everything lies in the region, and another process reads and writes it."
	parts := shared allocateDuring: [ #(1 2) parallelCollect: [ :i | Array with: i ] ].
	[ (parts at: 1) at: 1 put: #changed ] future value.
	self assert: #(#changed 2) equals: (parts collect: [ :each | each at: 1 ]) asLiteralArray.
	"With a region of its own around it the operation is admitted, and the units are this process's alone."
	workspace := OwnedRegion create.
	units := shared allocateDuring: [ workspace allocateDuring: [ Example43CollectionsInASharedRegion unitsNotingIn: ran ] ].
	self assert: ((ran at: 1) and: [ ran at: 2 ]).
	(units at: 1) at: 1 put: #mine.
	self assert: #(#mine 2) equals: (units collect: [ :each | each at: 1 ]) asLiteralArray.
	kept := shared allocateDuring: [ Array new: 1 ].
	self assert: #BoundaryViolation equals: (ExampleFault of: [ kept at: 1 put: (units at: 1) ])
]
