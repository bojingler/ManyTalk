"A fixture of Tessera-Homes-Tests: as TesseraRankedFixture, but signals where its register has no rank for it, and with it does its hash."
Class {
	#name : #TesseraStrictlyRankedFixture,
	#superclass : #TesseraRankedFixture,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #accessing }
TesseraStrictlyRankedFixture >> rank [
	^ ranks at: crate
]
