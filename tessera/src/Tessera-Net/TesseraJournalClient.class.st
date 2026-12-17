"I am a caller's connection to the non-production journal's process (TesseraJournalLoop; TM6's slice 6k2), blocking, as TesseraAuthorityClient is: each request is a frame out and its answer a frame back (TesseraFrames, TesseraJournalWire). notes answers every call the journal recorded, { micros. home. target. operation. arguments. answer } each, in their order, asked notesPerAnswer at a time, for a caller's history. connectToPort: answers nil where no connection is made."
Class {
	#name : #TesseraJournalClient,
	#superclass : #IdentityObject,
	#instVars : [ 'socket' ],
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraJournalClient class >> connectMillis [
	^ 2000
]

{ #category : #'instance creation' }
TesseraJournalClient class >> connectToPort: aPort [
	"A client of the journal's process listening on the loopback port aPort, or nil when no connection is made (a port nobody listens on, or one not granted, T32)."
	| connected |
	connected := [ NetSocket connectToPort: aPort timeoutMillis: self connectMillis ] on: NetError do: [ :e | e return: nil ].
	connected isNil ifTrue: [ ^ nil ].
	^ self new setSocket: connected
]

{ #category : #'instance creation' }
TesseraJournalClient class >> connectToPort: aPort within: someMillis [
	"A client of the journal's process on aPort, trying again every 100 ms while it does not yet listen, for at most someMillis; nil when none is made."
	| var client var waited |
	waited := 0.
	[ client := self connectToPort: aPort.
	  client isNil and: [ waited < someMillis ] ] whileTrue: [
		SystemClock sleepMillis: 100.
		waited := waited + 100 ].
	^ client
]

{ #category : #connections }
TesseraJournalClient >> close [
	socket close
]

{ #category : #requests }
TesseraJournalClient >> notes [
	"Every note the journal's process holds, { micros. home. target. operation. arguments. answer } each, in order, read-only at every level."
	| all var more |
	all := OrderedCollection new.
	more := true.
	[ more ] whileTrue: [ | answer |
		TesseraFrames write: (TesseraJournalWire notesRequest: all size + 1) on: socket.
		answer := TesseraJournalWire answerFrom: (TesseraFrames readFrom: socket timeout: 5000).
		answer first = #notes ifFalse: [ ^ TesseraFrameError new signal: 'an answer of the journal that holds no notes' ].
		all addAll: (answer at: 2).
		more := answer at: 3 ].
	^ all asArray asReadOnlyCopy
]

{ #category : #initialization }
TesseraJournalClient >> setSocket: aSocket [
	socket := aSocket
]
