"I am a caller whose identity authority issues a session only after it was asked so many times (TesseraSessionPatienceTest)."
Class {
	#name : #TesseraLateSessionsCaller,
	#superclass : #TesseraNodeCaller,
	#instVars : [ 'refusals', 'asked' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #initialization }
TesseraLateSessionsCaller >> refusals: aCount [
	refusals := aCount.
	asked := OrderedCollection new
]

{ #category : #accessing }
TesseraLateSessionsCaller >> asked [
	^ asked asArray
]

{ #category : #delivering }
TesseraLateSessionsCaller >> sessionFor: aCallerName [
	asked add: aCallerName.
	refusals = 0 ifTrue: [ ^ true ].
	refusals := refusals - 1.
	^ false
]
