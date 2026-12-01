"TESSERA §1.2's example across two processes (milestone TM3's first slice; decision T21's moment), class side only. One process serves the example's home: manytalk run --project tessera --no-step-limit --eval 'TesseraNodeExample serveStock: 0 port: 7411' (TesseraNodeServer, until the process is stopped). Another is its caller: manytalk run --project tessera --connect 7411 --eval 'TesseraNodeExample exchangeWithPort: 7411', which is granted the node's port (decision T32: a process connects only to its own listeners and to the ports granted when it starts) and connects, asks the node's facts and a session, replenishes the stock by two under one key, retries the key and reads the count, and answers the line 'committed 2; retry same receipt true; read 2' — the request ran once, its retry was answered from the record (§1.4), the read follows it (§2.3). TM3's harness runs the pair (decision T30)."
Class {
	#name : #TesseraNodeExample,
	#superclass : #IdentityObject,
	#category : 'Tessera-Examples'
}

{ #category : #calling }
TesseraNodeExample class >> exchangeWithPort: aPort [
	"The caller's side, in another process: a line saying what the node answered."
	| client facts statement first again read |
	client := TesseraNodeClient connectToPort: aPort within: 20000.
	client ifNil: [ ^ 'no connection to port ' , aPort printString ].
	facts := client hello.
	statement := client sessionFor: 'alice'.
	first := client submit: (TesseraNodeClient attemptFor: facts send: #replenish: with: #(2) caller: 'alice' statement: statement token: 'tm3-first' attempt: 1).
	again := client submit: (TesseraNodeClient attemptFor: facts send: #replenish: with: #(2) caller: 'alice' statement: statement token: 'tm3-first' attempt: 2).
	read := client query: (TesseraNodeClient queryFor: facts send: #count with: #()) references: #().
	client close.
	(first isCommitted and: [ read kind = #read ]) ifFalse: [ ^ 'unexpected: ' , first kind , ' ' , again kind , ' ' , read kind ].
	^ 'committed ' , first result printString , '; retry same receipt ' , (again receipt = first receipt) printString , '; read ' , read result printString
]

{ #category : #serving }
TesseraNodeExample class >> serveStock: aCount port: aPort [
	"Deploy the example with aCount items here and serve its home on the loopback port aPort (0: one the system chooses) until the process ends; the Transcript says 'tessera node listening on <port>' once it listens, which manytalk run echoes on standard output as it is written."
	| deployment server |
	deployment := TesseraExampleDeployment withStock: aCount.
	server := TesseraNodeServer
		home: deployment home
		authority: deployment authority
		facts: { deployment configuration timeline. deployment configuration home. deployment stock oid }
		port: aPort.
	Transcript show: 'tessera node listening on ' , server port printString; cr.
	server serveUntilStopped
]

{ #category : #'across a group' }
TesseraNodeExample class >> nodeAfter: aNode response: aResponse of: aCount [
	"The node a redirect names, else the next one in turn."
	(aResponse notNil and: [ aResponse kind = #redirect and: [ aResponse text isInteger and: [ aResponse text between: 1 and: aCount ] ] ]) ifTrue: [ ^ aResponse text ].
	^ aNode \\ aCount + 1
]

{ #category : #'across a group' }
TesseraNodeExample class >> deliver: aBlock to: aPort [
	"aBlock's answer over a connection of its own to the node on aPort; nil when no connection is made, it breaks, or the node refuses the delivery."
	| client |
	client := TesseraNodeClient connectToPort: aPort.
	client isNil ifTrue: [ ^ nil ].
	^ [ [ aBlock value: client ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ]
]

{ #category : #'across a group' }
TesseraNodeExample class >> waitUntilGone: aPort within: someMillis [
	"Whether the node on aPort stops taking connections within someMillis."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | socket |
		socket := NetSocket connectToPort: aPort timeoutMillis: 1000.
		socket isNil ifTrue: [ ^ true ].
		socket close.
		SystemClock sleepMillis: 100 ].
	^ false
]

{ #category : #'across a group' }
TesseraNodeExample class >> sessionFrom: somePorts [
	"A session's statement for alice from the first node that issues one (Phase 0: one authority; every node's copy signs alike, so the statement verifies at each)."
	somePorts do: [ :each | | statement |
		statement := self deliver: [ :client | client sessionFor: 'alice' ] to: each.
		statement isNil ifFalse: [ ^ statement ] ].
	^ nil
]

{ #category : #'across a group' }
TesseraNodeExample class >> factsFrom: somePorts within: someMillis [
	"{ timeline. homeId. rootOid } from the first node, asked in turn, whose replica holds the root; nil when none does in someMillis."
	| var node deadline |
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | facts |
		facts := self deliver: [ :client | client hello ] to: (somePorts at: node).
		(facts notNil and: [ (facts at: 3) notNil ]) ifTrue: [ ^ facts ].
		node := node \\ somePorts size + 1.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #'across a group' }
TesseraNodeExample class >> submit: aSelector with: someArguments facts: someFacts statement: aStatement token: aToken attempt: anInteger ports: somePorts within: someMillis [
	"Deliver one attempt to the nodes in turn, following redirects, until one answers with a recorded outcome — committed, rejected, a request ID conflict —: { node. response }; nil when none does in someMillis."
	| attempt var node deadline |
	attempt := TesseraNodeClient attemptFor: someFacts send: aSelector with: someArguments caller: 'alice' statement: aStatement token: aToken attempt: anInteger.
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | response |
		response := self deliver: [ :client | client submit: attempt ] to: (somePorts at: node).
		(response notNil and: [ #(#committed #rejected #requestIdConflict) includes: response kind ]) ifTrue: [ ^ { node. response } ].
		node := self nodeAfter: node response: response of: somePorts size.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #'across a group' }
TesseraNodeExample class >> query: aSelector facts: someFacts ports: somePorts within: someMillis [
	"A strict query of the root delivered to the nodes in turn, following redirects, until one reads it (§2.3): { node. response }; nil when none does in someMillis."
	| bytes var node deadline |
	bytes := TesseraNodeClient queryFor: someFacts send: aSelector with: #().
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | response |
		response := self deliver: [ :client | client query: bytes references: #() ] to: (somePorts at: node).
		(response notNil and: [ response kind = #read ]) ifTrue: [ ^ { node. response } ].
		node := self nodeAfter: node response: response of: somePorts size.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #'across a group' }
TesseraNodeExample class >> rootAtPort: aPort within: someMillis [
	"Ask the node on aPort for its facts until its replica holds the root: a line saying whether it does within someMillis."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | facts |
		facts := self deliver: [ :client | client hello ] to: aPort.
		(facts notNil and: [ (facts at: 3) notNil ]) ifTrue: [ ^ 'root known at port ' , aPort printString ].
		SystemClock sleepMillis: 200 ].
	^ 'no root at port ' , aPort printString
]

{ #category : #'across a group' }
TesseraNodeExample class >> leaderChangeWithPorts: someClientPorts [
	"TM3's gate, the caller's side, in a process of its own granted the nodes' client ports (by node id): a line saying what happened across the leader's end."
	| facts statement first again read |
	facts := self factsFrom: someClientPorts within: 120000.
	facts isNil ifTrue: [ ^ 'no node told the root' ].
	statement := self sessionFrom: someClientPorts.
	statement isNil ifTrue: [ ^ 'no node issued a session' ].
	first := self submit: #replenish: with: #(2) facts: facts statement: statement token: 'tm3-gate' attempt: 1 ports: someClientPorts within: 60000.
	first isNil ifTrue: [ ^ 'no node committed the request' ].
	((first at: 2) isCommitted and: [ (first at: 2) result = 2 ]) ifFalse: [ ^ 'unexpected: ' , (first at: 2) kind ].
	Transcript show: 'committed at node ' , first first printString; cr.
	(self waitUntilGone: (someClientPorts at: first first) within: 60000) ifFalse: [ ^ 'node ' , first first printString , ' did not end' ].
	again := self submit: #replenish: with: #(2) facts: facts statement: statement token: 'tm3-gate' attempt: 2 ports: someClientPorts within: 60000.
	again isNil ifTrue: [ ^ 'no node answered the retry' ].
	read := self query: #count facts: facts ports: someClientPorts within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the read' ].
	^ 'leader ' , first first printString , ' ended; retry at node ' , again first printString , ': ' , (again at: 2) kind , ', same receipt ' , ((again at: 2) receipt = (first at: 2) receipt) printString , '; read ' , (read at: 2) result printString
]
