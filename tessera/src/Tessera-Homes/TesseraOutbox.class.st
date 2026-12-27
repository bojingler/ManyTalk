"I am the outbox as a turn's code sees it (TESSERA §1.2: Tessera outbox enqueue: (ShipOrder for: orderId)), class side only. enqueue: anInstruction records an external effect of the request whose turn runs: a value of kinds nil to 5 or a live reference (edition 18 R8, ""Instruction""), dispatched only after the transition commits, through the home's self-contained outbox item, the journal and the recipient (§6.4.1). It answers the effect's ordinal in its request. Outside a turn it signals TesseraEncodingError; inside a strict query the query is refused, as a store into a published object is (R5.6)."
Class {
	#name : #TesseraOutbox,
	#superclass : #IdentityObject,
	#category : 'Tessera-Homes'
}

{ #category : #effects }
TesseraOutbox class >> enqueue: anInstruction [
	^ (TesseraTurn ask: (TesseraEnqueue instruction: anInstruction)) ifNil: [ TesseraEncodingError new signal: 'the outbox belongs to a turn: enqueue: outside one' ]
]
