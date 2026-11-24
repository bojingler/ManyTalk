"Spike (b) of TM0: a resident object of a home, standing in for a RemoteObject: a count, the next item (another resident, which leaves the home as its reference), and a private part, an ordinary OrderedCollection that belongs to the home and may never leave it."
Class {
	#name : #SpikeItem,
	#superclass : #IdentityObject,
	#instVars : [ 'count', 'next', 'private' ],
	#category : 'Tessera-Spikes'
}

{ #category : #accessing }
SpikeItem >> count [
	^ count
]

{ #category : #accessing }
SpikeItem >> next [
	^ next
]

{ #category : #accessing }
SpikeItem >> privatePart [
	^ private
]

{ #category : #initialization }
SpikeItem >> setCount: anInteger next: anItem [
	count := anInteger.
	next := anItem.
	private := OrderedCollection new
]
