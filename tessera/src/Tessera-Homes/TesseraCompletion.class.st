"I am a key's completion in a home's request table (TESSERA §1.4, ""Exact recorded results""): the digest of its binding H(TCE(BIND)), the canonical bytes of its outcome (a RES or a REJ), the home revision it committed at and the canonical bytes of its receipt (RCPT, edition 18 R7). responseFor: answers a delivery of the key by what its own binding selects: the exact Committed or Rejected for the same binding, RequestIdConflict for another (§1.4, outcome decision rule 3). I belong to the home's actor."
Class {
	#name : #TesseraCompletion,
	#superclass : #IdentityObject,
	#instVars : [ 'bindingDigest', 'outcome', 'revision', 'receipt' ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraCompletion class >> binding: aDigest outcome: anOutcome revision: aRevision receipt: someBytes [
	"anOutcome is the canonical bytes of a RES or a REJ."
	^ self new setBinding: aDigest outcome: anOutcome revision: aRevision receipt: someBytes
]

{ #category : #testing }
TesseraCompletion >> isCommitted [
	"Told by the outcome's second byte, its first an array's head: RES is [20, ...], REJ [21, ...] (R7), and 20 has a head of one byte."
	^ (outcome at: 2) = 20
]

{ #category : #accessing }
TesseraCompletion >> receipt [
	^ receipt
]

{ #category : #answering }
TesseraCompletion >> responseFor: aBindingDigest [
	aBindingDigest = bindingDigest ifFalse: [ ^ TesseraResponse conflict ].
	^ self isCommitted
		ifTrue: [ TesseraResponse committed: outcome receipt: receipt revision: revision ]
		ifFalse: [ TesseraResponse rejected: outcome receipt: receipt revision: revision ]
]

{ #category : #accessing }
TesseraCompletion >> revision [
	^ revision
]

{ #category : #initialization }
TesseraCompletion >> setBinding: aDigest outcome: anOutcome revision: aRevision receipt: someBytes [
	bindingDigest := aDigest.
	outcome := anOutcome.
	revision := aRevision.
	receipt := someBytes
]

{ #category : #accessing }
TesseraCompletion >> status [
	"The key's durable status (§1.4), as a status observation names it (R8)."
	^ self isCommitted ifTrue: [ #committed ] ifFalse: [ #rejected ]
]

{ #category : #accessing }
TesseraCompletion >> bindingDigest [
	"H(TCE(BIND)) of the binding the key completed under (§1.4)."
	^ bindingDigest
]

{ #category : #accessing }
TesseraCompletion >> outcome [
	"The canonical bytes of the recorded outcome, a RES or a REJ (edition 18 R7)."
	^ outcome
]
