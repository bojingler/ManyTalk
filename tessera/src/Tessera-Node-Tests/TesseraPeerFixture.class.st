"I stand in for an open link and its channel, of a machine in one role, where a loop's answer to a request is asked for without a connection (TesseraLoopRequestsTest)."
Class {
	#name : #TesseraPeerFixture,
	#superclass : #IdentityObject,
	#instVars : [ 'machine', 'role' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraPeerFixture class >> machine: aName role: aRole [
	^ self new setMachine: aName utf8Encoded role: aRole
]

{ #category : #accessing }
TesseraPeerFixture >> channel [
	^ self
]

{ #category : #accessing }
TesseraPeerFixture >> machineId [
	^ machine
]

{ #category : #accessing }
TesseraPeerFixture >> peer [
	^ self
]

{ #category : #accessing }
TesseraPeerFixture >> peerMachine [
	^ machine
]

{ #category : #accessing }
TesseraPeerFixture >> peerRole [
	^ role
]

{ #category : #initialization }
TesseraPeerFixture >> setMachine: someBytes role: aRole [
	machine := someBytes.
	role := aRole
]
