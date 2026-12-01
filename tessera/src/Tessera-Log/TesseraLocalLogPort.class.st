"I am a home replica's port to its group's log when the log is TM1's one-replica TesseraLocalLog actor (the TESSERA session's TM2 world design: a home reaches its log through a port, so that the same home runs over the local log and over a simulated group of replicas). Each of my messages is a request to the log actor, answered at once: propose:home:payload: answers { index. term } of the committed entry; beginTerm, the new term; committedIndex; entriesFrom:, the committed entries from an index, verified; crashPoint: answers #continue, since a local log injects no faults."
Class {
	#name : #TesseraLocalLogPort,
	#superclass : #IdentityObject,
	#instVars : [ 'log' ],
	#category : 'Tessera-Log'
}

{ #category : #'instance creation' }
TesseraLocalLogPort class >> on: aLogReference [
	^ self new setLog: aLogReference
]

{ #category : #terms }
TesseraLocalLogPort >> beginTerm [
	^ (log request: #beginTerm) observation value
]

{ #category : #reading }
TesseraLocalLogPort >> committedIndex [
	^ (log request: #committedIndex) observation value
]

{ #category : #faults }
TesseraLocalLogPort >> crashPoint: aName [
	"A local log injects no faults."
	^ #continue
]

{ #category : #reading }
TesseraLocalLogPort >> entriesFrom: anIndex [
	^ (log request: #entriesFrom: with: anIndex) observation value
]

{ #category : #proposing }
TesseraLocalLogPort >> propose: aType home: aHome payload: someBytes [
	^ (log request: #propose:home:payload: withArguments: { aType. aHome. someBytes } asReadOnlyCopy) observation value
]

{ #category : #initialization }
TesseraLocalLogPort >> setLog: aLogReference [
	log := aLogReference
]

{ #category : #terms }
TesseraLocalLogPort >> leaderTermFor: aTermOrNil [
	"The term this replica leads in: the one it began, or, when it holds none, a new one (a replica on the local log leads from its first state-dependent admission on; §2.1, §1.1.1)."
	^ aTermOrNil ifNil: [ self beginTerm ]
]

{ #category : #faults }
TesseraLocalLogPort >> arm: aName [
	"A local log injects no faults: nothing to arm."
	^ aName
]

{ #category : #terms }
TesseraLocalLogPort >> leaderHint [
	"The one replica of a local log always leads: no other leader to name."
	^ nil
]
