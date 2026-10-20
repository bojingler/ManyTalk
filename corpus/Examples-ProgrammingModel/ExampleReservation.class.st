"Fixture of example 18 (§33.6 item 18): a stock reservation as a value. sku and quantity are its
equality key; picks — how the reservation was gathered from the bins — is a non-key field that
holds whatever ExampleStockroom recorded: a working OrderedCollection, a read-only Array, or a
String describing them. The value is completed and immutable in every case, and equal to any
reservation of the same sku and quantity (§1.7.1); only an identity it embeds decides whether it
can cross an abort boundary (§19.3: 'an identity reference to a discarded allocation remains
forbidden even when embedded in an immutable value or used only as an equality-key component')."
Class {
	#name : #ExampleReservation,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #sku, #quantity, #picks ],
	#equalityKey : [ #sku, #quantity ],
	#category : 'Examples-ProgrammingModel'
}

{ #category : #'instance creation' }
ExampleReservation class >> sku: aSymbol quantity: anInteger picks: anObject [
	^ self basicNew setSku: aSymbol quantity: anInteger picks: anObject; complete
]

{ #category : #initialization }
ExampleReservation >> setSku: aSymbol quantity: anInteger picks: anObject [
	sku := aSymbol.
	quantity := anInteger.
	picks := anObject
]

{ #category : #accessing }
ExampleReservation >> sku [
	^ sku
]

{ #category : #accessing }
ExampleReservation >> quantity [
	^ quantity
]

{ #category : #accessing }
ExampleReservation >> picks [
	^ picks
]
