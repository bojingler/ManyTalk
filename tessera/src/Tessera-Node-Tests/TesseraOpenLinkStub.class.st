"I stand in for a loop's kept channel to the authority (TesseraKeptLink) and for the link that it holds, open until I am closed: what is written on me is answered by my block (TesseraLoopRestTest)."
Class {
	#name : #TesseraOpenLinkStub,
	#superclass : #IdentityObject,
	#instVars : [ 'answer', 'written', 'closed' ],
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
TesseraOpenLinkStub >> close [
	closed := true
]

{ #category : #channel }
TesseraOpenLinkStub >> isOpen [
	^ closed isNil
]

{ #category : #channel }
TesseraOpenLinkStub >> link [
	^ self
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
