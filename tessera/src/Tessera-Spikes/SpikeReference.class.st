"Spike (b) of TM0: the form a remote object has outside its home, a value of two fields, the 16-byte OID (its first 8 bytes the home's key, the rest a serial) and the timeline. Being a reference-free value it crosses every boundary and is == to every other reference with the same fields. What Object and ValueObject define it answers itself (class, yourself, isNil, printString, ...); every other message it forwards, through doesNotUnderstand:, to SpikeRouter, which asks the home and answers what the home answered, a resident object of the home converted to its reference."
Class {
	#name : #SpikeReference,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #oid, #timeline ],
	#equalityKey : [ #oid, #timeline ],
	#category : 'Tessera-Spikes'
}

{ #category : #'instance creation' }
SpikeReference class >> oid: aByteArray timeline: anInteger [
	^ self basicNew setOid: aByteArray timeline: anInteger; complete
]

{ #category : #forwarding }
SpikeReference >> doesNotUnderstand: aMessage [
	^ SpikeRouter route: aMessage selector arguments: aMessage arguments to: self
]

{ #category : #accessing }
SpikeReference >> homeKey [
	"The home's key, the OID's first 8 bytes as an Integer."
	| var key |
	key := 0.
	1 to: 8 do: [ :i | key := (key bitShift: 8) + (oid at: i) ].
	^ key
]

{ #category : #accessing }
SpikeReference >> oid [
	^ oid
]

{ #category : #initialization }
SpikeReference >> setOid: aByteArray timeline: anInteger [
	oid := aByteArray.
	timeline := anInteger
]

{ #category : #accessing }
SpikeReference >> timeline [
	^ timeline
]
