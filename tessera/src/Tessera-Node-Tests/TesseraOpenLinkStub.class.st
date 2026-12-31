"I stand in for a loop's kept channel to the authority (TesseraKeptLink), open for ever: what is written on me is answered by my block (TesseraLoopRestTest)."
Class {
	#name : #TesseraOpenLinkStub,
	#superclass : #IdentityObject,
	#instVars : [ 'answer', 'written' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #'instance creation' }
TesseraOpenLinkStub class >> answering: aBlock [
	^ self new answer: aBlock
]

{ #category : #initialization }
TesseraOpenLinkStub >> answer: aBlock [
	answer := aBlock
]

{ #category : #channel }
TesseraOpenLinkStub >> isOpen [
	^ true
]

{ #category : #channel }
TesseraOpenLinkStub >> links [
	"What I am answered comes through my block, and never on a channel."
	^ #()
]

{ #category : #channel }
TesseraOpenLinkStub >> stepAt: aMillis [
	^ self
]

{ #category : #channel }
TesseraOpenLinkStub >> write: aPayload [
	written := aPayload.
	^ answer value
]

{ #category : #channel }
TesseraOpenLinkStub >> written [
	"The last payload written on me; nil before the first."
	^ written
]
