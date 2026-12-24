"The pool for callers at a node's port for them, its bound scaled to two as a gate run may (TESSERA §7.10, 'The pool for callers'; Appendix A, 'Channels and pending connections')."
Class {
	#name : #TesseraCallerPoolTest,
	#superclass : #TesseraNodeServerTest,
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraCallerPoolTest class >> testSelectors [
	"Mine alone: what I inherit runs in its own class."
	^ #(#testAFurtherCallerIsRefusedUntilOneLeaves)
]

{ #category : #helpers }
TesseraCallerPoolTest >> serve [
	replica := TesseraKeepingReplica spawn.
	server := TesseraNodeServer
		homes: { { replica. { 1. 5. #[7] } } }
		group: 1
		connections: (TesseraConnections
			trust: (TesseraTestDeployment trustOf: 'node-1' deployment: 'tessera-server')
			pools: (TesseraChannelPools callers: 2 others: 2)).
	server listenOn: 0
]

{ #category : #tests }
TesseraCallerPoolTest >> testAFurtherCallerIsRefusedUntilOneLeaves [
	"Two channels are open. A third caller's credential is good and its opening is refused, however often it tries: no message of its reaches the home. The first caller leaves, and the third one's next opening succeeds and its request is served."
	| alice first bob carol third |
	self serve.
	first := self linkAs: 'alice'.
	alice := callers last.
	bob := self linkAs: 'bob'.
	3 timesRepeat: [ self assert: (self linkAs: 'carol') isNil ].
	self assert: (server status at: 2) equals: 2.
	self assert: (replica request: #keptCount) observation value equals: 0.
	alice write: (TesseraWire submit: (self attemptOf: 'alice' token: 't1')) to: first.
	self passUntil: [ (server status at: 3) = 1 ].
	(replica request: #answerNext: with: (TesseraResponse notAdmitted: #Busy)) observation value.
	self assert: (self next: first of: alice) text equals: #Busy.
	first close.
	self passUntil: [ (server status at: 2) = 1 ].
	third := self linkAs: 'carol'.
	self deny: third isNil.
	carol := callers last.
	carol write: (TesseraWire submit: (self attemptOf: 'carol' token: 't1')) to: third.
	self passUntil: [ (server status at: 3) = 1 ].
	(replica request: #answerNext: with: (TesseraResponse notAdmitted: #QueueFull)) observation value.
	self assert: (self next: third of: carol) text equals: #QueueFull.
	self assert: bob isOpen
]
