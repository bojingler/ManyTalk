"A fence for TesseraRaftNode's tests (TM4's slice 4f2): it answers isLive as a test sets it (live:), live at first, standing in for a voter's TesseraLeaseHolder."
Class {
	#name : #TesseraFenceStub,
	#superclass : #IdentityObject,
	#instVars : [ 'live' ],
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #'instance creation' }
TesseraFenceStub class >> live [
	^ self new live: true
]

{ #category : #accessing }
TesseraFenceStub >> isLive [
	^ live
]

{ #category : #accessing }
TesseraFenceStub >> live: aBoolean [
	live := aBoolean
]
