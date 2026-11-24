"Spike (b) of TM0: the behaviour of an actor standing in for a home that holds resident objects, two SpikeItems (the root, count 5, and its next, count 3). Each resident has an OID, the home's key in its first 8 bytes and a serial in the rest; table maps an OID to its resident, references a resident to its SpikeReference. query:arguments:oid: is a strict query: it sends the message to the resident and exports the answer, a resident converted to its reference in this, the home's one reply path, any other object answered as it is, so that a home-private object is refused at the boundary. query:arguments:oid:replyTo: answers on the caller's queue instead of the turn's reply."
Class {
	#name : #SpikeRefHome,
	#superclass : #IdentityObject,
	#instVars : [ 'homeKey', 'table', 'references', 'root' ],
	#category : 'Tessera-Spikes'
}

{ #category : #'instance creation' }
SpikeRefHome class >> newActorBehaviour: aHomeKey [
	^ self new setUp: aHomeKey
]

{ #category : #exporting }
SpikeRefHome >> export: anObject [
	"The home's one reply path: a resident leaves as its reference, everything else as it is."
	^ references at: anObject ifAbsent: [ anObject ]
]

{ #category : #publishing }
SpikeRefHome >> publish: anItem serial: aSerial [
	| buffer oid |
	buffer := ByteBuffer new: 16.
	1 to: 8 do: [ :i |
		buffer at: i put: ((homeKey bitShift: (8 - i) * -8) bitAnd: 255).
		buffer at: 8 + i put: ((aSerial bitShift: (8 - i) * -8) bitAnd: 255) ].
	oid := buffer asByteArray.
	table at: oid put: anItem.
	references at: anItem put: (SpikeReference oid: oid timeline: 1)
]

{ #category : #queries }
SpikeRefHome >> query: aSelector arguments: anArray oid: anOid [
	^ self export: ((table at: anOid) perform: aSelector withArguments: anArray)
]

{ #category : #queries }
SpikeRefHome >> query: aSelector arguments: anArray oid: anOid replyTo: aSharedReference [
	(SharedQueue on: aSharedReference) nextPut: (self query: aSelector arguments: anArray oid: anOid)
]

{ #category : #queries }
SpikeRefHome >> rootReference [
	^ references at: root
]

{ #category : #initialization }
SpikeRefHome >> setUp: aHomeKey [
	| second first |
	homeKey := aHomeKey.
	table := Dictionary new.
	references := IdentityDictionary new.
	second := SpikeItem new setCount: 3 next: nil.
	first := SpikeItem new setCount: 5 next: second.
	self publish: first serial: 1.
	self publish: second serial: 2.
	root := first
]
