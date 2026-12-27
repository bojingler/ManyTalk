"Fixture (ConformanceWithheldCauseTest): an actor that keeps an exception and fails later with it as the cause."
Class {
	#name : #ConformanceKeepingActor,
	#superclass : #IdentityObject,
	#instVars : [ 'kept' ],
	#category : 'Conformance-Borrowing'
}

{ #category : #turns }
ConformanceKeepingActor >> keep: aString [
	kept := KeyNotFound new messageText: aString; yourself.
	^ nil
]

{ #category : #turns }
ConformanceKeepingActor >> fail [
	^ (ConformanceWithheldCauseTest causedBy: kept) signal
]
