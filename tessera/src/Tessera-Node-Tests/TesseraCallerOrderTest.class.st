"Which node a caller asks first, and when it waits (TesseraNodeCaller submit:with:reading:token:as:within:): a request begins at the node that answered last with authority, and one that names the leader is followed at once (§2.3)."
Class {
	#name : #TesseraCallerOrderTest,
	#superclass : #TestCase,
	#category : 'Tessera-Node-Tests'
}

{ #category : #running }
TesseraCallerOrderTest >> after: someResponses [
	"What a new caller of three nodes does for one request that someResponses answer in turn; the caller, to go on with."
	^ TesseraScriptedCaller new nodes: 3 answers: someResponses; yourself
]

{ #category : #running }
TesseraCallerOrderTest >> submitBy: aCaller [
	"The node that answered, and what was asked on the way."
	| answer |
	answer := aCaller submit: #replenish: with: #(1) reading: #() token: 'k' as: 'alice' within: 60000.
	^ { answer first. aCaller takeAsked }
]

{ #category : #running }
TesseraCallerOrderTest >> committed [
	^ TesseraResponse kind: #committed outcome: nil receipt: nil revision: 1 text: nil
]

{ #category : #tests }
TesseraCallerOrderTest >> testARedirectIsFollowedAtOnceAndRemembered [
	| caller var answer |
	caller := self after: { TesseraResponse redirect: 3. self committed }.
	answer := self submitBy: caller.
	self assert: (answer at: 1) equals: 3.
	self assert: (answer at: 2) equals: #(1 3) asArray.
	answer := self submitBy: caller.
	self assert: (answer at: 2) equals: #(3) asArray
]

{ #category : #tests }
TesseraCallerOrderTest >> testTwoNodesThatNameEachOtherAreNotAskedWithoutAPause [
	| caller var answer |
	caller := self after: { TesseraResponse redirect: 2. TesseraResponse redirect: 1. TesseraResponse redirect: 2. TesseraResponse redirect: 1. self committed }.
	answer := self submitBy: caller.
	self assert: (answer at: 2) equals: #(1 2 0 1 2 0 1) asArray
]

{ #category : #tests }
TesseraCallerOrderTest >> testARedirectThatNamesNobodyElseWaits [
	"Without a hint the next node in turn is asked; a node that names itself is asked again, as it was."
	| caller var answer |
	caller := self after: { TesseraResponse redirect: nil. TesseraResponse redirect: 2. self committed }.
	answer := self submitBy: caller.
	self assert: (answer at: 2) equals: #(1 0 2 0 2) asArray
]

{ #category : #tests }
TesseraCallerOrderTest >> testANodeOutOfReachIsAskedOnce [
	"Node 1 is out of reach: the request goes on to node 2, and the next one begins there. When node 2 is gone the others are asked in turn."
	| caller var answer |
	caller := self after: { nil. self committed. self committed. nil. self committed }.
	answer := self submitBy: caller.
	self assert: (answer at: 2) equals: #(1 0 2) asArray.
	answer := self submitBy: caller.
	self assert: (answer at: 2) equals: #(2) asArray.
	answer := self submitBy: caller.
	self assert: (answer at: 1) equals: 3.
	self assert: (answer at: 2) equals: #(2 0 3) asArray
]

{ #category : #tests }
TesseraCallerOrderTest >> testAReadAndARequestThatMayBeRefusedDoTheSame [
	| caller read |
	caller := self after: { TesseraResponse redirect: 2. self committed }.
	(caller submitOrRefusal: #replenish: with: #(1) token: 'k' as: 'alice' within: 60000).
	self assert: caller takeAsked equals: #(1 2) asArray.
	read := TesseraResponse kind: #read outcome: nil receipt: nil revision: 1 text: nil.
	caller nodes: 3 answers: { TesseraResponse redirect: 3. read }.
	self assert: (caller query: #count with: #() within: 60000) first equals: 3.
	self assert: caller takeAsked equals: #(2 3) asArray
]
