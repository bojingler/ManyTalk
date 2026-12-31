"A restored home asks for further ranges in its new allocation incarnation (TESSERA §1.1.1, §6.4.3; TM9's slice 9d): the authority gives none for the abandoned one. The ranges are those of TesseraFurtherRangeTest, 24 OIDs and 12 effect IDs, in blocks of 2 and 1."
Class {
	#name : #TesseraRestoredRangesTest,
	#superclass : #TesseraRestorationCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #running }
TesseraRestoredRangesTest >> classNames [
	^ #(#TesseraShopFixture #TesseraItemFixture)
]

{ #category : #running }
TesseraRestoredRangesTest >> rootClass [
	^ #TesseraShopFixture
]

{ #category : #running }
TesseraRestoredRangesTest >> configure: aConfiguration [
	^ super configure: (aConfiguration withBlocksOf: 2 effects: 1 reserving: 1 and: 1)
]

{ #category : #running }
TesseraRestoredRangesTest >> prepare: anAuthority [
	super prepare: anAuthority.
	(anAuthority request: #rangeSizes: with: #(24 12)) observation value.
	^ anAuthority
]

{ #category : #tests }
TesseraRestoredRangesTest >> testARestoredHomeAsksForRangesOfItsNewIncarnation [
	| dave committed ranges |
	self assert: (self submit: (self attempt: #stock:count: with: { 'a'. 1 } token: 'a' session: alice attempt: 1) at: self leader) isCommitted.
	self backUp.
	self restore.
	self activate.
	dave := self sessionOf: 'dave'.
	committed := (1 to: 30) count: [ :i |
		(self submit: (self attempt: #stock:count: with: { 'w' , i printString. 1 } token: i printString session: dave attempt: 1) at: self leader) isCommitted ].
	self assert: committed equals: 30.
	ranges := (((self ask: #committedLog) select: [ :each | each type = #rangeReservation ]) collect: [ :each | TesseraTce decode: each payload ]) asArray select: [ :each | (each at: 3) = 1 ].
	self assert: ranges notEmpty.
	self assert: (ranges allSatisfy: [ :each | (each at: 4) = 2 and: [ (each at: 6) > configuration highSerial ] ]) description: ranges printString
]
