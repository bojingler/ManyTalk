"I am the address of a one-replica log whose port (TesseraSteppedPort) has something happen at one chosen contact of its home with it: #lead, another replica of the home does its work there as the leader of a later term, and the lead comes back; #end, the home's turn ends by itself, as the kernel ends one that runs out of memory; #leadThenEnd, both, the other leader's work before the home's first contact; or #full, the log has no room for what is proposed there. The home learns nothing and commits nothing except through its port, so these are all the moments at which a change outside can matter to a turn."
Class {
	#name : #TesseraSteppedAddress,
	#superclass : #TesseraLogAddress,
	#kind : #value,
	#fields : [ #log, #kind, #at, #works, #armed, #hits, #asked ],
	#equalityKey : [ #log, #at ],
	#category : 'Tessera-Homes-Tests'
}

{ #category : #'instance creation' }
TesseraSteppedAddress class >> log: aLogReference kind: aKind at: anInteger works: someWorks queues: someQueues [
	"someWorks are the messages { actor. selector. arguments } of the other replica; someQueues { a token while contacts are counted. the contact that was hit. what the home asks of the journal and the recipient }."
	^ self basicNew setLog: aLogReference kind: aKind at: anInteger works: someWorks queues: someQueues; complete
]

{ #category : #initialization }
TesseraSteppedAddress >> setLog: aLogReference kind: aKind at: anInteger works: someWorks queues: someQueues [
	log := aLogReference.
	kind := aKind.
	at := anInteger.
	works := someWorks.
	armed := someQueues first.
	hits := someQueues at: 2.
	asked := someQueues last
]

{ #category : #ports }
TesseraSteppedAddress >> newPort [
	^ TesseraSteppedPort new setPort: (TesseraLocalLogPort on: log) kind: kind at: at works: works armed: (SharedQueue on: armed) hits: (SharedQueue on: hits) asked: (SharedQueue on: asked)
]
