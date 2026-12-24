"I stand in for one end of a secured connection in tests of what is built above one (TesseraChannelLink): I answer the messages of NetSocket that its users send. pairNamed:chunk:handshake: makes the two ends, joined in memory: what one writes the other reads in pieces of at most chunk bytes, the carrier's handshake is done at an end once it was asked for it handshake times and both ends asked to be secured, and both answer the same exporter, a digest over the pair's name and the context. room: bounds what an end may send ahead of the other's reading. Nothing here waits, and nothing is secret."
Class {
	#name : #TesseraStandInSocket,
	#superclass : #IdentityObject,
	#instVars : [ 'peer', 'arrived', 'buffer', 'chunk', 'handshake', 'name', 'open', 'openedCount', 'room', 'notMade' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraStandInSocket class >> pairNamed: aString chunk: aCount handshake: aTurnCount [
	"{ one end. the other }."
	| one other |
	one := self new setName: aString chunk: aCount handshake: aTurnCount.
	other := self new setName: aString chunk: aCount handshake: aTurnCount.
	one peer: other.
	other peer: one.
	^ { one. other }
]

{ #category : #writing }
TesseraStandInSocket >> arrive: someBytes [
	arrived := arrived , someBytes
]

{ #category : #carrier }
TesseraStandInSocket >> asked [
	"Whether this end asked to be secured."
	^ open notNil
]

{ #category : #reading }
TesseraStandInSocket >> available [
	^ buffer size
]

{ #category : #ending }
TesseraStandInSocket >> close [
	open := false
]

{ #category : #carrier }
TesseraStandInSocket >> exporterFor: aContext [
	^ TesseraSha384 digestOf: name utf8Encoded , aContext
]

{ #category : #accessing }
TesseraStandInSocket >> isOpen [
	^ open == true
]

{ #category : #carrier }
TesseraStandInSocket >> isSecured [
	notMade ifTrue: [ ^ NetError signal: 'the connection was refused, or not made in its time' ].
	peer asked ifFalse: [ ^ false ].
	handshake > 0 ifTrue: [ handshake := handshake - 1 ].
	^ handshake = 0
]

{ #category : #carrier }
TesseraStandInSocket >> wasNotMade [
	"The two ends are joined from the start, unless a test said otherwise (refuse)."
	^ notMade
]

{ #category : #carrier }
TesseraStandInSocket >> opened [
	openedCount := openedCount + 1
]

{ #category : #accessing }
TesseraStandInSocket >> openedCount [
	"How often the pending place was given back."
	^ openedCount
]

{ #category : #initialization }
TesseraStandInSocket >> peer: anEnd [
	peer := anEnd
]

{ #category : #carrier }
TesseraStandInSocket >> secureAs: aSymbol [
	open := true
]

{ #category : #carrier }
TesseraStandInSocket >> refuse [
	"From now on my connection was begun, and nobody took it (NetSocket wasNotMade)."
	notMade := true
]

{ #category : #initialization }
TesseraStandInSocket >> setName: aString chunk: aCount handshake: aTurnCount [
	name := aString.
	chunk := aCount.
	handshake := aTurnCount.
	arrived := #[].
	buffer := #[].
	open := nil.
	openedCount := 0.
	notMade := false
]

{ #category : #reading }
TesseraStandInSocket >> take: aCount [
	| taken |
	taken := buffer copyFrom: 1 to: aCount.
	buffer := buffer copyFrom: aCount + 1 to: buffer size.
	^ taken
]

{ #category : #reading }
TesseraStandInSocket >> tesseraPull: milliseconds [
	| count |
	open == true ifFalse: [ ^ #closed ].
	arrived isEmpty ifTrue: [ ^ peer isOpen ifTrue: [ #none ] ifFalse: [ #closed ] ].
	count := chunk min: arrived size.
	buffer := buffer , (arrived copyFrom: 1 to: count).
	arrived := arrived copyFrom: count + 1 to: arrived size.
	^ #data
]

{ #category : #writing }
TesseraStandInSocket >> write: someBytes [
	(open == true and: [ peer isOpen ]) ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	peer arrive: someBytes
]

{ #category : #writing }
TesseraStandInSocket >> tesseraWrite: someBytes within: milliseconds [
	"As NetSocket tesseraWrite:within:, with the room that room: gives."
	| count |
	(open == true and: [ peer isOpen ]) ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	count := room isNil ifTrue: [ someBytes size ] ifFalse: [ someBytes size min: ((room - peer arrivedSize) max: 0) ].
	peer arrive: (someBytes copyFrom: 1 to: count).
	^ count
]

{ #category : #writing }
TesseraStandInSocket >> room: aCountOrNil [
	"From now on my peer's connection holds at most aCountOrNil bytes that it has not read; nil for any number."
	room := aCountOrNil
]

{ #category : #accessing }
TesseraStandInSocket >> arrivedSize [
	"How many bytes came that were not read."
	^ arrived size
]
