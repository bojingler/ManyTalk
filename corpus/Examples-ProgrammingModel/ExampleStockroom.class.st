"Fixture of example 18 (§33.6 item 18): reserves a quantity of one sku from bins, an owned
Dictionary of bin -> count, taking from the bins in order and recording each pick (bin -> taken)
in a working OrderedCollection. A reservation the bins cannot fill signals
ExampleReservationRejected with the reservation value, its picks field holding what the record
block made of the working collection: the collection itself, a read-only copy, or a String that
describes it. Class-side methods only."
Class {
	#name : #ExampleStockroom,
	#superclass : #IdentityObject,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #reserving }
ExampleStockroom class >> reserve: aQuantity of: aSku from: aBins recording: aBlock [
	"Take aQuantity of aSku from aBins and answer the ExampleReservation, its picks being the value
	of aBlock with the working collection of picks; when the bins hold less, signal
	ExampleReservationRejected with that reservation — the bins already decremented, which the
	caller's transaction undoes."
	| picks var missing |
	picks := OrderedCollection new.
	missing := aQuantity.
	aBins keys sorted do: [ :bin |
		| taken |
		taken := missing min: (aBins at: bin).
		taken > 0 ifTrue: [
			aBins at: bin put: (aBins at: bin) - taken.
			picks add: bin -> taken.
			missing := missing - taken ] ].
	missing > 0 ifTrue: [
		^ (ExampleReservationRejected
			reservation: (ExampleReservation sku: aSku quantity: aQuantity picks: (aBlock value: picks)))
				signal: 'short of stock' ].
	^ ExampleReservation sku: aSku quantity: aQuantity picks: (aBlock value: picks)
]
