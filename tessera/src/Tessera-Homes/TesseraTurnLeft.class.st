"I am signalled by a home's turn to leave the transaction its evaluation ran in (ADR-T01 C.1, spike (a)): my escape schema carries the canonical bytes of the entry the turn encoded — the transition, the root's publication or the result of a strict query — out of the attempt as immutable bytes, while every write of the evaluation is rolled back. The home's turn catches me outside the transaction; no handler of the application's sees me."
Class {
	#name : #TesseraTurnLeft,
	#superclass : #Error,
	#instVars : [ 'entry' ],
	#escapeSchema : { #tag : #TesseraTurnLeft, #delivery : #typed, #fields : { #messageText : #immutableText, #entry : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraTurnLeft class >> entry: someBytes [
	^ self new setEntry: someBytes
]

{ #category : #accessing }
TesseraTurnLeft >> entry [
	^ entry
]

{ #category : #initialization }
TesseraTurnLeft >> setEntry: someBytes [
	entry := someBytes
]
