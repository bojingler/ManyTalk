"I am signalled when a request is recorded as rejected (TESSERA §1.4, ""What is recorded as Rejected""), or a strict query failed at its home: outcome is the canonical bytes of the REJ (edition 16 R7); reason and detail decode it. A recorded rejection is permanent: every retry of the key signals me again."
Class {
	#name : #TesseraRejected,
	#superclass : #Error,
	#instVars : [ 'outcome' ],
	#escapeSchema : { #tag : #TesseraRejected, #delivery : #typed, #fields : { #messageText : #immutableText, #outcome : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}

{ #category : #'instance creation' }
TesseraRejected class >> outcome: someBytes [
	^ self new setOutcome: someBytes
]

{ #category : #accessing }
TesseraRejected >> detail [
	^ TesseraValues valueOf: ((TesseraTce decode: outcome) at: 3)
]

{ #category : #accessing }
TesseraRejected >> outcome [
	^ outcome
]

{ #category : #accessing }
TesseraRejected >> reason [
	"1 an application-signalled failure, 9 UndeclaredRead, … (R7)."
	^ (TesseraTce decode: outcome) at: 2
]

{ #category : #initialization }
TesseraRejected >> setOutcome: someBytes [
	outcome := someBytes
]
