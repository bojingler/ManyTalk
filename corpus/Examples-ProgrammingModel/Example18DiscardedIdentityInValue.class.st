"Example 18 of spec §33.6: rejection of a discarded identity embedded inside an otherwise valid
value payload (§19.3, §19.5, §19.8, §19.11.4, §19.11.6; ADR-019 L.3, L.6).

Inside Transaction atomic:, ExampleStockroom reserves a quantity of a sku from bins (an owned
Dictionary it decrements) and records its picks in a working OrderedCollection. When the bins
cannot fill the reservation it signals ExampleReservationRejected carrying the ExampleReservation
value — sku and quantity its equality key, the picks a non-key field — as a #completedValue
payload. The reservation is a valid value in every other respect: completed, immutable, equal to
any reservation of the same sku and quantity. But its picks field refers to an identity object the
aborted attempt allocated, and no such identity can be preserved, embedded in a value or not
(§19.5; §19.3: 'an identity reference to a discarded allocation remains forbidden even when
embedded in an immutable value or used only as an equality-key component'). The export therefore
cannot be faithful, and it does not pretend to be: the delivery falls back to a descriptive
TransactionFailure tagged #ExampleReservationRejected, with reason #descriptive, its description
marked as omitting and without the reservation field — a required payload that fails validation
is not silently omitted from a typed reconstruction (§19.11.6) —, so no handler of
ExampleReservationRejected runs, and the rollback restores the bins. Nothing refers into the
discarded attempt afterwards: after a collection the failure is unchanged.

Read-only content does not change it: a read-only Array the attempt copied the picks into is
still an identity object (§19.11.4: 'immutable-content identity objects are still identity
objects'), rejected the same way. The fix is to describe at signal time
(docs/use/compatibility-plan.md row 33): with the picks recorded as a String, the reservation is
reference-free and crosses typed, its non-key field included (§19.3, F-34.3-055). See
docs/understand/programming-model/18-discarded-identity-in-value.md."
Class {
	#name : #Example18DiscardedIdentityInValue,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #fixtures }
Example18DiscardedIdentityInValue >> bins [
	"Two bins of one bolt each: a reservation of three cannot be filled."
	^ Dictionary new
		at: #bin1 put: 1;
		at: #bin2 put: 1;
		yourself
]

{ #category : #fixtures }
Example18DiscardedIdentityInValue >> reserveFrom: aBins recording: aBlock [
	"The failure the handlers outside receive when three bolts are reserved from aBins inside a
	transaction, the picks recorded through aBlock: a TransactionFailure, or the reservation of a
	typed ExampleReservationRejected."
	^ [ [ Transaction atomic: [ ExampleStockroom reserve: 3 of: #bolt from: aBins recording: aBlock ] ]
		on: ExampleReservationRejected
		do: [ :e | e return: e reservation ] ]
			on: TransactionFailure
			do: [ :e | e return: e ]
]

{ #category : #examples }
Example18DiscardedIdentityInValue >> testAWorkingCollectionInTheValueMakesTheExportDescriptive [
	<conforms: 'E-33.6-18'>
	| bins failure description |
	bins := self bins.
	failure := self reserveFrom: bins recording: [ :picks | picks ].
	"No typed reconstruction: the reservation embeds the attempt's working collection."
	self assert: TransactionFailure equals: failure class.
	self assert: failure isDescriptive.
	self assert: #descriptive equals: failure reason.
	self assert: #ExampleReservationRejected equals: failure tag.
	description := failure description.
	self assert: description isOmitted.
	self assert: 'short of stock' equals: description messageText.
	self assert: #absent equals: (description fieldAt: #reservation ifAbsent: [ #absent ]).
	"The value was valid otherwise: equal by its key to a reservation without picks."
	self assert: (ExampleReservation sku: #bolt quantity: 3 picks: OrderedCollection new)
		equals: (ExampleReservation sku: #bolt quantity: 3 picks: nil).
	"The abort restored the bins; nothing refers into the discarded attempt."
	self assert: 1 equals: (bins at: #bin1).
	self assert: 1 equals: (bins at: #bin2).
	RuntimeDiagnostics collectGarbage.
	self assert: description == failure description.
	self assert: #absent equals: (description fieldAt: #reservation ifAbsent: [ #absent ])
]

{ #category : #examples }
Example18DiscardedIdentityInValue >> testReadOnlyContentIsStillAnIdentity [
	<conforms: 'E-33.6-18'>
	| failure |
	failure := self reserveFrom: self bins recording: [ :picks | picks asArray asReadOnlyCopy ].
	self assert: TransactionFailure equals: failure class.
	self assert: #ExampleReservationRejected equals: failure tag.
	self assert: failure description isOmitted.
	self assert: #absent equals: (failure description fieldAt: #reservation ifAbsent: [ #absent ])
]

{ #category : #examples }
Example18DiscardedIdentityInValue >> testAReservationDescribedAtSignalTimeCrossesTyped [
	<conforms: 'E-33.6-18'>
	| bins reservation |
	bins := self bins.
	reservation := self reserveFrom: bins recording: [ :picks | picks printString ].
	self assert: ExampleReservation equals: reservation class.
	self assert: #bolt equals: reservation sku.
	self assert: 3 equals: reservation quantity.
	self assert: 'an OrderedCollection(#bin1 -> 1 #bin2 -> 1)' equals: reservation picks.
	self assert: 1 equals: (bins at: #bin1).
	"An array literal is a value too (§1.11), unlike the read-only Array."
	self
		assert: #(#bin1 #bin2)
		equals: (self
			reserveFrom: self bins
			recording: [ :picks | (picks collect: [ :each | each key ]) asArray asLiteralArray ]) picks
]
