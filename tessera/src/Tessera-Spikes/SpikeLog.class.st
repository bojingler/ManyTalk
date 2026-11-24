"Spike (a) of TM0: the behaviour of an actor standing in for a home's replicated log. propose: records an encoded change and answers its index, as a commit would; a home's turn waits for that answer before it applies the change. No replication, no durability: only the turn's shape is under test."
Class {
	#name : #SpikeLog,
	#superclass : #IdentityObject,
	#instVars : [ 'entries' ],
	#category : 'Tessera-Spikes'
}

{ #category : #'instance creation' }
SpikeLog class >> newActorBehaviour: anArgument [
	^ self new setUp
]

{ #category : #logging }
SpikeLog >> propose: aByteArray [
	entries add: aByteArray.
	^ entries size
]

{ #category : #initialization }
SpikeLog >> setUp [
	entries := OrderedCollection new
]

{ #category : #accessing }
SpikeLog >> size [
	^ entries size
]
