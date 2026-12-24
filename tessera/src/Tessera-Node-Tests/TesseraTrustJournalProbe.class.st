"I am a trust journal whose process stops before a record: once I hold limit records, append: signals TesseraAuthorityUnavailable and keeps nothing (TesseraTrustStoreTest)."
Class {
	#name : #TesseraTrustJournalProbe,
	#superclass : #TesseraTrustJournal,
	#instVars : [ 'limit' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #records }
TesseraTrustJournalProbe >> append: aRecord [
	(limit notNil and: [ self size >= limit ]) ifTrue: [ ^ TesseraAuthorityUnavailable new signal: 'stopped' ].
	^ super append: aRecord
]

{ #category : #stopping }
TesseraTrustJournalProbe >> limit: aNumber [
	limit := aNumber
]
