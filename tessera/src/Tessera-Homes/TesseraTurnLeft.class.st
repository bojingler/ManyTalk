"I am signalled by a home's turn to leave the transaction its evaluation ran in (ADR-T01 C.1, spike (a)): my escape schema carries the canonical bytes of the entry the turn encoded — the transition, the root's publication or the result of a strict query — out of the attempt as immutable bytes, while every write of the evaluation is rolled back. The home's turn catches me outside the transaction; no handler of the application's sees me. A transition's outbox charge — what its effects charge the outbox quota, each item at its full self-contained size (§2.4) — comes out with it, encoded as an integer (charge), so that the leader reserves it within its group's quota before proposing the entry without decoding the entry again (TesseraHome evaluateAttempt:staging:; TM6's slice 6i); 0 for every other entry."
Class {
	#name : #TesseraTurnLeft,
	#superclass : #Error,
	#instVars : [ 'entry', 'charge' ],
	#escapeSchema : { #tag : #TesseraTurnLeft, #delivery : #typed, #fields : { #messageText : #immutableText, #entry : #immutableBytes, #charge : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraTurnLeft class >> entry: someBytes [
	^ self new setEntry: someBytes
]

{ #category : #accessing }
TesseraTurnLeft >> entry [
	^ entry
]

{ #category : #initialization }
TesseraTurnLeft >> setEntry: someBytes [
	entry := someBytes
]

{ #category : #'instance creation' }
TesseraTurnLeft class >> entry: someBytes charge: anInteger [
	^ self new setEntry: someBytes charge: anInteger
]

{ #category : #initialization }
TesseraTurnLeft >> setEntry: someBytes charge: anInteger [
	entry := someBytes.
	charge := TesseraTce encode: anInteger
]

{ #category : #accessing }
TesseraTurnLeft >> charge [
	"The bytes the entry's outbox items charge the outbox quota; 0 where none was given."
	^ charge ifNil: [ 0 ] ifNotNil: [ :bytes | TesseraTce decode: bytes ]
]
