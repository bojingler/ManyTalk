"Fixture of RemoteStandInTest (ADR-T01 D.1-D.3, the decision T10; slice tessera-hood-standin): a
remote object's class under the third root, RemoteObject. Its class side answers every message
a stand-in of it forwards with the read-only record { aSelector. anArray. aStandIn }, so that a
test reads what arrived at remoteForward:arguments:to: and what did not; its instance side, a
balance, is what a resident made by basicNew answers itself, an ordinary identity object without
the stand-in's bit. The class variable Persisted holds a stand-in the boot phase makes, so that
the image carries one through the build's save and every load (ADR-T01 D.1: the collector and the
image copy the bit with the header)."
Class {
	#name : #RemoteStandInFixture,
	#superclass : #RemoteObject,
	#instVars : [ 'balance' ],
	#classVars : [ 'Persisted' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
RemoteStandInFixture class >> initialize [
	"Boot phase: a stand-in the image carries (sealed with the class side, ADR-014)."
	Persisted := RemoteStandIn for: self oid: #[1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16] timeline: 3
]

{ #category : #accessing }
RemoteStandInFixture class >> persisted [
	^ Persisted
]

{ #category : #forwarding }
RemoteStandInFixture class >> remoteForward: aSelector arguments: anArray to: aStandIn [
	"The fixture's route: the forward itself, as a read-only record."
	^ { aSelector. anArray. aStandIn } asReadOnlyCopy
]

{ #category : #accessing }
RemoteStandInFixture >> balance [
	^ balance
]

{ #category : #accessing }
RemoteStandInFixture >> balance: anInteger [
	balance := anInteger
]
