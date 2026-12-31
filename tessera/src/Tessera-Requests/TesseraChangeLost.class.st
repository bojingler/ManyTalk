"I am signalled when a request was carried out, and the home's state does not contain its change any more (LATE; the decision T93): the home was restored from a backup that was made before, and what the old machines showed about the request was found only after the home had gone on. The request does not run again under its ID, and its effects outside were not sent by the restored home. Whoever handles me decides whether the work is to be done again, as a new request; until then the change is missing.

hasResult says whether the answer of that time is still known, and result is it; to resume me is to take it: the send that signalled me then answers as if nothing were missing. late is the record that says so, as canonical bytes."
Class {
	#name : #TesseraChangeLost,
	#superclass : #Error,
	#instVars : [ 'outcome', 'late' ],
	#escapeSchema : { #tag : #TesseraChangeLost, #delivery : #typed, #fields : { #messageText : #immutableText, #outcome : #immutableBytes, #late : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Requests'
}

{ #category : #'instance creation' }
TesseraChangeLost class >> outcome: outcomeBytesOrNil late: lateBytes [
	^ self new setOutcome: outcomeBytesOrNil late: lateBytes
]

{ #category : #testing }
TesseraChangeLost >> isResumable [
	^ true
]

{ #category : #testing }
TesseraChangeLost >> hasResult [
	^ outcome notNil
]

{ #category : #accessing }
TesseraChangeLost >> result [
	"What the request answered; a live reference is a TesseraQualifiedReference."
	^ TesseraValues valueOf: ((TesseraTce decode: outcome) at: 4)
]

{ #category : #accessing }
TesseraChangeLost >> late [
	^ late
]

{ #category : #accessing }
TesseraChangeLost >> lineage [
	"The recovery lineage in which the request was carried out."
	^ (TesseraTce decode: late) at: 3
]

{ #category : #initialization }
TesseraChangeLost >> setOutcome: outcomeBytesOrNil late: lateBytes [
	outcome := outcomeBytesOrNil.
	late := lateBytes
]
