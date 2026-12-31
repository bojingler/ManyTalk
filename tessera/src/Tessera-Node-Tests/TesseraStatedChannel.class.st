"What TesseraRestorationDesk asks of a channel: whose it is, and in which role (TM9's slice 9g1)."
Class {
	#name : #TesseraStatedChannel,
	#superclass : #IdentityObject,
	#instVars : [ 'machineId', 'peerRole' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraStatedChannel class >> callerNamed: aName [
	^ self new setMachine: aName utf8Encoded role: (TesseraTrustRecords caller: aName utf8Encoded)
]

{ #category : #initialization }
TesseraStatedChannel >> setMachine: aMachineId role: aRole [
	machineId := aMachineId.
	peerRole := aRole
]

{ #category : #accessing }
TesseraStatedChannel >> peer [
	^ self
]

{ #category : #accessing }
TesseraStatedChannel >> machineId [
	^ machineId
]

{ #category : #accessing }
TesseraStatedChannel >> peerRole [
	^ peerRole
]
