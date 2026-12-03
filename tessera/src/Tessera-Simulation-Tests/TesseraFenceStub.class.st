"A fence for TesseraRaftNode's tests (TM4's slice 4f2): it answers isLive as a test sets it (live:), live at first, standing in for a voter's TesseraLeaseHolder; and it keeps the records of the validations its voter tells it of (validated:, validations; 4f3)."
Class {
	#name : #TesseraFenceStub,
	#superclass : #IdentityObject,
	#instVars : [ 'live', 'validations' ],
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

{ #category : #accessing }
TesseraFenceStub >> validated: aRecord [
	"My voter validated, making aRecord { logIndex. logTerm. term. vote } eligible."
	validations isNil ifTrue: [ validations := OrderedCollection new ].
	validations add: aRecord
]

{ #category : #accessing }
TesseraFenceStub >> validations [
	"The records of my voter's validations, in order."
	^ validations isNil ifTrue: [ #() ] ifFalse: [ validations asArray ]
]
