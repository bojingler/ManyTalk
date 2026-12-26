"Fixture of RemoteStandInTest (ADR-T01 D.11): a remote object's class whose route answers what TESSERA's
answers inside a turn, a staged object walked by the deep copy that asks (deepCopyIn:), so that the
stand-ins it holds are asked after it. The staged objects are Dictionaries, which hash and compare by what
they hold: number 1 has the key { number 2. 1 }, number 2 the key { number 3. 1 }, number 3 no stand-in,
number 4 the key { number 1. 1 }."
Class {
	#name : #RemoteStagedFixture,
	#superclass : #RemoteObject,
	#category : 'Kernel-Tests'
}

{ #category : #'instance creation' }
RemoteStagedFixture class >> number: anInteger [
	"The stand-in of object number anInteger."
	^ RemoteStandIn for: self oid: (ByteArray withAll: ((1 to: 16) asArray collect: [ :each | anInteger ])) timeline: 7
]

{ #category : #forwarding }
RemoteStagedFixture class >> remoteCopyOf: aStandIn mode: aSymbol in: copies [
	| number held |
	number := aStandIn oid at: 1.
	held := number = 3 ifTrue: [ #leaf ] ifFalse: [ self number: (#(2 3 0 1) at: number) ].
	^ copies at: aStandIn put: ((Dictionary new at: { held. 1 } put: number; yourself) deepCopyIn: copies)
]
