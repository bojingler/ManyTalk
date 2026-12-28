"I stand in for a machine's connections (TesseraConnections) where every attempt takes 700 ms and nobody takes the connection, as with a machine that is off, or on Windows a port where nobody listens. I count the attempts (TesseraClientPatienceTest)."
Class {
	#name : #TesseraSlowDoorStub,
	#superclass : #IdentityObject,
	#instVars : [ 'attempts' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraSlowDoorStub >> attempts [
	^ attempts ifNil: [ 0 ]
]

{ #category : #'making and accepting' }
TesseraSlowDoorStub >> openTo: aMachineId port: aPort role: aRole peerRole: anotherRole millis: milliseconds [
	attempts := self attempts + 1.
	SystemClock sleepMillis: 700.
	^ NetError new signal: 'nobody took the connection'
]
