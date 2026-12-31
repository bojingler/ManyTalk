"I am a caller whose nodes answer from a list (TesseraCallerOrderTest): asked holds the number of each node that got a delivery, and 0 for each pause between two."
Class {
	#name : #TesseraScriptedCaller,
	#superclass : #TesseraNodeCaller,
	#instVars : [ 'answers', 'asked' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #initialization }
TesseraScriptedCaller >> nodes: aCount answers: someResponses [
	"Each of someResponses answers one delivery, nil where no channel opens; the last one answers every further one."
	ports := (1 to: aCount) asArray.
	facts := { 1. nil. TesseraOids oidOfHome: 1 serial: 1 }.
	answers := someResponses.
	asked := OrderedCollection new
]

{ #category : #accessing }
TesseraScriptedCaller >> takeAsked [
	"What happened since I was asked last."
	| taken |
	taken := asked asArray.
	asked := OrderedCollection new.
	^ taken
]

{ #category : #delivering }
TesseraScriptedCaller >> deliver: aBlock operation: aSelector request: aRequest to: aNode as: aCallerName [
	| answer |
	asked add: aNode.
	answer := answers at: 1.
	answers size > 1 ifTrue: [ answers := answers copyFrom: 2 to: answers size ].
	^ answer
]

{ #category : #delivering }
TesseraScriptedCaller >> attemptFor: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName [
	^ aToken
]

{ #category : #delivering }
TesseraScriptedCaller >> pause [
	asked add: 0
]

{ #category : #channels }
TesseraScriptedCaller >> callers [
	^ #('alice')
]
