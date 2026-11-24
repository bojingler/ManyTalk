"A fixture of Tessera-Objects-Tests: a remote object holding a count, a label, a history (OrderedCollection), prices (Dictionary), tags (Set), a supplier (another remote object of its home) and elsewhere (a reference to an object of another home)."
Class {
	#name : #TesseraStockFixture,
	#superclass : #TesseraObject,
	#instVars : [ 'count', 'label', 'history', 'prices', 'tags', 'supplier', 'elsewhere' ],
	#category : 'Tessera-Objects-Tests'
}

{ #category : #accessing }
TesseraStockFixture >> count [
	^ count
]

{ #category : #accessing }
TesseraStockFixture >> elsewhere [
	^ elsewhere
]

{ #category : #accessing }
TesseraStockFixture >> history [
	^ history
]

{ #category : #accessing }
TesseraStockFixture >> label [
	^ label
]

{ #category : #accessing }
TesseraStockFixture >> prices [
	^ prices
]

{ #category : #initialization }
TesseraStockFixture >> setCount: anInteger supplier: aSupplier elsewhere: aReference [
	count := anInteger.
	label := 'widgets'.
	history := OrderedCollection new.
	history add: 3; add: 2.
	prices := Dictionary new.
	prices at: #chf put: 12; at: #eur put: 11.
	tags := Set new.
	tags add: #new; add: 7.
	supplier := aSupplier.
	elsewhere := aReference
]

{ #category : #accessing }
TesseraStockFixture >> supplier [
	^ supplier
]

{ #category : #accessing }
TesseraStockFixture >> supplier: aSupplier [
	supplier := aSupplier
]

{ #category : #accessing }
TesseraStockFixture >> tags [
	^ tags
]
