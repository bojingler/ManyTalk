"I am a harness's channel to the non-production journal's process (TesseraJournalLoop; TM6's slice 6k2), as TesseraAuthorityClient is one to the authority's: each request is a frame out and its answer a frame back (TesseraJournalWire). notes answers every call the journal recorded, { micros. home. target. operation. arguments. answer } each, in their order, asked notesPerAnswer at a time, for a caller's history. The notes are the evidence of a run and no part of TESSERA: a caller may ask for them, and for nothing else (TesseraWireRoles)."
Class {
	#name : #TesseraJournalClient,
	#superclass : #TesseraWireClient,
	#category : 'Tessera-Net'
}

{ #category : #'instance creation' }
TesseraJournalClient class >> to: aMachineId port: aPort role: aRole over: someConnections within: someMillis [
	"A client of the journal on the machine aMachineId, this machine speaking in the role aRole; nil where no channel opens within someMillis."
	^ self to: aMachineId port: aPort role: aRole peerRole: TesseraTrustRecords journal over: someConnections within: someMillis
]

{ #category : #requests }
TesseraJournalClient >> notes [
	"Every note the journal's process holds, { micros. home. target. operation. arguments. answer } each, in order, read-only at every level."
	| all var more |
	all := OrderedCollection new.
	more := true.
	[ more ] whileTrue: [ | answer |
		link write: (TesseraJournalWire notesRequest: all size + 1).
		answer := TesseraJournalWire answerFrom: (link nextPayloadWithin: 5000).
		answer first = #notes ifFalse: [ ^ TesseraFrameError new signal: 'an answer of the journal that holds no notes' ].
		all addAll: (answer at: 2).
		more := answer at: 3 ].
	^ all asArray asReadOnlyCopy
]
