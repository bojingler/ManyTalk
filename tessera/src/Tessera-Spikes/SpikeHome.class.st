"Spike (a) of TM0: the behaviour of an actor standing in for one home, its state a stock of 10. A request is one turn: the turn evaluates the operation inside Transaction atomic:, encodes the change and the result, and leaves the transaction by a SpikeTurnLeft, whose escape schema carries both out as bytes while the attempt's writes are rolled back; it then proposes the change to its log (an actor), waits for the log's answer while it keeps the actor's exclusion, and applies the change inside a second transaction. The answer of reserve:padding: reports the stock after the abort and after the application, the log index, the size of the change that came out and the decoded result."
Class {
	#name : #SpikeHome,
	#superclass : #IdentityObject,
	#instVars : [ 'log', 'stock' ],
	#category : 'Tessera-Spikes'
}

{ #category : #'instance creation' }
SpikeHome class >> newActorBehaviour: aLogReference [
	^ self new setLog: aLogReference
]

{ #category : #applying }
SpikeHome >> apply: aDiff [
	stock := self decode: aDiff
]

{ #category : #encoding }
SpikeHome >> decode: aByteArray [
	^ ((((aByteArray at: 1) bitShift: 24) + ((aByteArray at: 2) bitShift: 16)) + ((aByteArray at: 3) bitShift: 8)) + (aByteArray at: 4)
]

{ #category : #encoding }
SpikeHome >> diffFor: anInteger padding: extra [
	| encoded buffer |
	encoded := self encode: anInteger.
	buffer := ByteBuffer new: 4 + extra.
	1 to: 4 do: [ :i | buffer at: i put: (encoded at: i) ].
	^ buffer asByteArray
]

{ #category : #encoding }
SpikeHome >> encode: anInteger [
	| buffer |
	buffer := ByteBuffer new: 4.
	buffer at: 1 put: ((anInteger bitShift: -24) bitAnd: 255).
	buffer at: 2 put: ((anInteger bitShift: -16) bitAnd: 255).
	buffer at: 3 put: ((anInteger bitShift: -8) bitAnd: 255).
	buffer at: 4 put: (anInteger bitAnd: 255).
	^ buffer asByteArray
]

{ #category : #evaluating }
SpikeHome >> evaluateReserve: n padding: extra [
	"Inside the attempt: change the state, encode the change and the result, and leave."
	stock := stock - n.
	^ (SpikeTurnLeft
		diff: (self diffFor: stock padding: extra)
		result: (self encode: stock)) signal: 'the turn leaves its transaction'
]

{ #category : #requests }
SpikeHome >> reserve: n [
	^ self reserve: n padding: 0
]

{ #category : #requests }
SpikeHome >> reserve: n padding: extra [
	"One request as one turn: evaluate inside a transaction and leave it, propose the change, wait for the commit, apply the change."
	| left afterAbort index |
	left := [ Transaction atomic: [ self evaluateReserve: n padding: extra ] ]
		on: SpikeTurnLeft
		do: [ :e | e return: e ].
	afterAbort := stock.
	index := (log request: #propose: with: left diff) observation value.
	Transaction atomic: [ self apply: left diff ].
	^ { afterAbort. stock. index. left diff size. (self decode: left result) } asReadOnlyCopy
]

{ #category : #initialization }
SpikeHome >> setLog: aLogReference [
	log := aLogReference.
	stock := 10
]

{ #category : #accessing }
SpikeHome >> stock [
	^ stock
]

{ #category : #requests }
SpikeHome >> tryActorSendInTransaction [
	"An actor send inside the turn's transaction must be refused before effect."
	^ [ Transaction atomic: [ log send: #size. #sent ] ]
		on: TransactionEffectError
		do: [ :e | e return: #refused ]
]
