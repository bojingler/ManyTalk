"The failure of Example38WithheldLedger: a posting that the ledger does not cover. My schema lets the
ledger survive the end of a transaction, which is right for the process that owns it, and says with
#summary what everybody else is told instead: that there was one."
Class {
	#name : #ExampleUncoveredPosting,
	#superclass : #Error,
	#instVars : [ 'ledger', 'missing' ],
	#escapeSchema : { #tag : #ExampleUncoveredPosting, #delivery : #typed, #fields : { #messageText : #immutableText, #ledger : #survivingReference, #missing : #scalar }, #summary : { #ledger : #absent } },
	#category : 'Examples-ProgrammingModel'
}

{ #category : #signalling }
ExampleUncoveredPosting class >> signalIn: aLedger missing: anAmount [
	^ self new setLedger: aLedger missing: anAmount; signal: 'insufficient funds'
]

{ #category : #initialization }
ExampleUncoveredPosting >> setLedger: aLedger missing: anAmount [
	ledger := aLedger.
	missing := anAmount
]

{ #category : #accessing }
ExampleUncoveredPosting >> ledger [
	^ ledger
]

{ #category : #accessing }
ExampleUncoveredPosting >> missing [
	^ missing
]
