"I am a caller of a group of TESSERA nodes, in a process of its own granted their client ports (ports, by node id), and I keep what I send and receive as the checker's history (the branch's decision T27; tessera/docs/history-format.md). Every delivery goes over a connection of its own (deliver:operation:request:to:): once a connection is made it is recorded as an invocation at that node, and the answer, when one comes, as its reply; a delivery that finds no node listening is not recorded, since nothing reached the group. factsWithin: and sessionFor: ask for the home's facts and a session's statement (not recorded). submit:with:token:within: delivers a keyed request to the nodes in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome; query:within: a strict query of the root until a node reads it. waitUntilGone:within: notes, for the reader, the end of a node it sees. writeHistory:configuration:entries: writes the history on the Transcript between a line '>>> tessera-history <name>' and a line '<<< tessera-history': the header from the deployment's configuration (every node builds the same, TesseraNodeMain), my events in the order I saw them, then the committed entries a node gave (entriesFrom:). leaderChangeWithPorts:deployment:root:classes: is TM3's gate, the caller's side."
Class {
	#name : #TesseraNodeCaller,
	#superclass : #IdentityObject,
	#instVars : [ 'ports', 'facts', 'caller', 'statement', 'history', 'faults', 'deliveries', 'attempts', 'origin' ],
	#category : 'Tessera-Node'
}

{ #category : #'the gate' }
TesseraNodeCaller class >> leaderChangeWithPorts: someClientPorts deployment: aName root: aRootName classes: someNames [
	"TM3's gate, the caller's side (§8 across processes): replenish the stock by two under one key at the leader; once the harness has killed that node, retry the key at the nodes that remain and read the count. Then write the run as the checker's history (T27) and answer a line saying what happened across the leader's end."
	| client first again read configuration entries |
	client := self ports: someClientPorts.
	(client factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(client sessionFor: 'alice') ifFalse: [ ^ 'no node issued a session' ].
	first := client submit: #replenish: with: #(2) token: 'tm3-gate' within: 60000.
	first isNil ifTrue: [ ^ 'no node committed the request' ].
	((first at: 2) isCommitted and: [ (first at: 2) result = 2 ]) ifFalse: [ ^ 'unexpected: ' , (first at: 2) kind ].
	Transcript show: 'committed at node ' , first first printString; cr.
	(client waitUntilGone: first first within: 60000) ifFalse: [ ^ 'node ' , first first printString , ' did not end' ].
	again := client submit: #replenish: with: #(2) token: 'tm3-gate' within: 60000.
	again isNil ifTrue: [ ^ 'no node answered the retry' ].
	read := client query: #count within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the read' ].
	configuration := TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: aName utf8Encoded) deployment: aName utf8Encoded root: aRootName classes: someNames.
	entries := client entriesFrom: read first.
	entries isNil ifTrue: [ ^ 'node ' , read first printString , ' gave no entries' ].
	client writeHistory: 'tm3-leader-change' configuration: configuration entries: entries.
	^ 'leader ' , first first printString , ' ended; retry at node ' , again first printString , ': ' , (again at: 2) kind , ', same receipt ' , ((again at: 2) receipt = (first at: 2) receipt) printString , '; read ' , (read at: 2) result printString
]

{ #category : #'instance creation' }
TesseraNodeCaller class >> ports: someClientPorts [
	"A caller of the nodes whose client ports someClientPorts lists by node id."
	^ self new setPorts: someClientPorts
]

{ #category : #'the gate' }
TesseraNodeCaller class >> rootAtPort: aPort within: someMillis [
	"Ask the node on aPort for its facts until its replica holds the root: a line saying whether it does within someMillis."
	^ ((self ports: { aPort }) factsWithin: someMillis)
		ifTrue: [ 'root known at port ' , aPort printString ]
		ifFalse: [ 'no root at port ' , aPort printString ]
]

{ #category : #delivering }
TesseraNodeCaller >> ask: aBlock at: aNode [
	"aBlock's answer over a connection of its own to node aNode, not recorded; nil when no connection is made, it breaks, or the node refuses the delivery."
	| client |
	client := TesseraNodeClient connectToPort: (ports at: aNode).
	client isNil ifTrue: [ ^ nil ].
	^ [ [ aBlock value: client ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ]
]

{ #category : #delivering }
TesseraNodeCaller >> deliver: aBlock operation: aSelector request: aRequest to: aNode [
	"aBlock's answer over a connection of its own to node aNode, recorded: the invocation once the connection is made (aSelector, #submit:, #lookUp: or #query:, with aRequest, an attempt or a query's bytes), then the reply when a response comes. nil when no connection is made, it breaks, or the node refuses the delivery."
	| client id response |
	client := TesseraNodeClient connectToPort: (ports at: aNode).
	client isNil ifTrue: [ ^ nil ].
	deliveries := deliveries + 1.
	id := deliveries.
	history add: { self now. #invoke. id. aNode. aSelector. aRequest } asReadOnlyCopy.
	response := [ [ aBlock value: client ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ].
	response class == TesseraResponse ifTrue: [ history add: { self now. #reply. id. response } asReadOnlyCopy ].
	^ response
]

{ #category : #history }
TesseraNodeCaller >> entriesFrom: aNode [
	"The group's committed entries as node aNode's replica has them, from the first (TesseraNodeClient entriesFrom:); nil when it gives none."
	^ self ask: [ :client | client entriesFrom: 1 ] at: aNode
]

{ #category : #accessing }
TesseraNodeCaller >> facts [
	"{ timeline. homeId. rootOid } of the home, once a node told them (factsWithin:)."
	^ facts
]

{ #category : #delivering }
TesseraNodeCaller >> factsWithin: someMillis [
	"Ask the nodes in turn for the home's facts until one whose replica holds the root tells them; whether one did within someMillis."
	| var node deadline |
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | told |
		told := self ask: [ :client | client hello ] at: node.
		(told notNil and: [ (told at: 3) notNil ]) ifTrue: [
			facts := told.
			^ true ].
		node := node \\ ports size + 1.
		SystemClock sleepMillis: 100 ].
	^ false
]

{ #category : #accessing }
TesseraNodeCaller >> history [
	"My events so far, in the order I saw them: { ms. #invoke. delivery. node. operation. request } and { ms. #reply. delivery. response }."
	^ history asArray asReadOnlyCopy
]

{ #category : #history }
TesseraNodeCaller >> historyLinesFor: aConfiguration entries: someEntries [
	"The run as the checker's history (TesseraHistoryWriter): the header from aConfiguration, my events and the faults I saw in the order I saw them, then someEntries, the group's committed log."
	^ TesseraHistoryWriter new linesFor: history asArray log: faults asArray entries: someEntries configuration: aConfiguration voters: ports size
]

{ #category : #delivering }
TesseraNodeCaller >> nodeAfter: aNode response: aResponse [
	"The node a redirect names, else the next one in turn."
	(aResponse notNil and: [ aResponse kind = #redirect and: [ aResponse text isInteger and: [ aResponse text between: 1 and: ports size ] ] ]) ifTrue: [ ^ aResponse text ].
	^ aNode \\ ports size + 1
]

{ #category : #accessing }
TesseraNodeCaller >> now [
	"Milliseconds since I was made, the events' time, for the reader."
	^ SystemClock monotonicMillis - origin
]

{ #category : #delivering }
TesseraNodeCaller >> query: aSelector within: someMillis [
	"A strict query of the root delivered to the nodes in turn, following redirects, until one reads it (§2.3): { node. response }; nil when none does in someMillis."
	| bytes var node deadline |
	bytes := TesseraNodeClient queryFor: facts send: aSelector with: #().
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | response |
		response := self deliver: [ :client | client query: bytes references: #() ] operation: #query: request: bytes to: node.
		(response notNil and: [ response kind = #read ]) ifTrue: [ ^ { node. response } ].
		node := self nodeAfter: node response: response.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #delivering }
TesseraNodeCaller >> sessionFor: aCallerName [
	"A session's statement for aCallerName from the first node that issues one (Phase 0: one authority, whose copy in every node signs alike); whether one did."
	1 to: ports size do: [ :node | | issued |
		issued := self ask: [ :client | client sessionFor: aCallerName ] at: node.
		issued isNil ifFalse: [
			caller := aCallerName.
			statement := issued.
			^ true ] ].
	^ false
]

{ #category : #initialization }
TesseraNodeCaller >> setPorts: someClientPorts [
	ports := someClientPorts asArray asReadOnlyCopy.
	history := OrderedCollection new.
	faults := OrderedCollection new.
	deliveries := 0.
	attempts := 0.
	origin := SystemClock monotonicMillis
]

{ #category : #delivering }
TesseraNodeCaller >> submit: aSelector with: someArguments token: aToken within: someMillis [
	"Deliver a keyed request of the send form to the root, under my session and aToken, to the nodes in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome — committed, rejected, a request ID conflict —: { node. response }; nil when none does in someMillis."
	| var node deadline |
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | attempt response |
		attempts := attempts + 1.
		attempt := TesseraNodeClient attemptFor: facts send: aSelector with: someArguments caller: caller statement: statement token: aToken attempt: attempts.
		response := self deliver: [ :client | client submit: attempt ] operation: #submit: request: attempt to: node.
		(response notNil and: [ #(#committed #rejected #requestIdConflict) includes: response kind ]) ifTrue: [ ^ { node. response } ].
		node := self nodeAfter: node response: response.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #delivering }
TesseraNodeCaller >> waitUntilGone: aNode within: someMillis [
	"Whether node aNode stops taking connections within someMillis; its end, once seen, is noted as a fault for the reader of the history."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | socket |
		socket := NetSocket connectToPort: (ports at: aNode) timeoutMillis: 1000.
		socket isNil ifTrue: [
			faults add: { self now. #fault. #crash. aNode } asReadOnlyCopy.
			^ true ].
		socket close.
		SystemClock sleepMillis: 100 ].
	^ false
]

{ #category : #history }
TesseraNodeCaller >> writeHistory: aName configuration: aConfiguration entries: someEntries [
	"Write the run's history on the Transcript between a line '>>> tessera-history aName' and a line '<<< tessera-history', for a harness to hand to the checker (T27)."
	Transcript show: '>>> tessera-history ' , aName; cr.
	(self historyLinesFor: aConfiguration entries: someEntries) do: [ :line | Transcript show: line; cr ].
	Transcript show: '<<< tessera-history'; cr
]
