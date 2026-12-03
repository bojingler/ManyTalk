"I am a caller of a group of TESSERA nodes, in a process of its own granted their client ports (ports, by node id), and I keep what I send and receive as the checker's history (the branch's decision T27; tessera/docs/history-format.md). Every delivery goes over a connection of its own (deliver:operation:request:to:): once a connection is made it is recorded as an invocation at that node, and the answer, when one comes, as its reply; a delivery that finds no node listening is not recorded, since nothing reached the group. factsWithin: and sessionFor: ask for the home's facts and a caller's session (not recorded; sessions holds one statement per caller's name). submit:with:token:as:within: delivers a keyed request to the nodes in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome; query:within: a strict query of the root until a node reads it; leader is the node that answered last with authority. submitWithoutReply:with:token:as: sends a request there and closes its connection without reading the answer: §8's lost reply, recorded as an invocation and a dropped reply. waitUntilGone:within: and waitUntilBack:within: note, for the reader, the end and the return of a node they see. writeHistory:configuration:entries: writes the history on the Transcript between a line '>>> tessera-history <name>' and a line '<<< tessera-history': the header from the deployment's configuration (every node builds the same, TesseraNodeMain), my events in the order I saw them, then the committed entries a node gave (entriesFrom:). decisiveCaseWithPorts:deployment:root:classes: is TM3's gate, the caller's side."
Class {
	#name : #TesseraNodeCaller,
	#superclass : #IdentityObject,
	#instVars : [ 'ports', 'facts', 'sessions', 'leader', 'history', 'faults', 'deliveries', 'attempts', 'origin' ],
	#category : 'Tessera-Node'
}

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
		(response notNil and: [ response kind = #read ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		node := self nodeAfter: node response: response.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #delivering }
TesseraNodeCaller >> sessionFor: aCallerName [
	"A session's statement for aCallerName from the first node that relays one from the identity authority (TM4's slice 4f4: a node answers that the authority is unavailable while it is down), kept for the caller's requests; whether one did."
	1 to: ports size do: [ :node | | issued |
		issued := self ask: [ :client | client sessionFor: aCallerName ] at: node.
		issued isNil ifFalse: [
			sessions at: aCallerName put: issued.
			^ true ] ].
	^ false
]

{ #category : #initialization }
TesseraNodeCaller >> setPorts: someClientPorts [
	ports := someClientPorts asArray asReadOnlyCopy.
	sessions := Dictionary new.
	history := OrderedCollection new.
	faults := OrderedCollection new.
	deliveries := 0.
	attempts := 0.
	origin := SystemClock monotonicMillis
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

{ #category : #'the gate' }
TesseraNodeCaller class >> decisiveCaseWithPorts: someClientPorts deployment: aName root: aRootName classes: someNames [
	"TM3's gate, the caller's side: TESSERA §8's decisive case across processes, in two phases, the harness killing and restarting nodes on my Transcript's lines. Phase 1: replenish the stock by two under one key at the leader A ('committed at node A'); once the harness has killed A, retry the key at the nodes that remain and read the count ('phase 1: …'). Phase 2, once the harness has restarted A and its replica holds the home: sell one item to alice at the leader X and lose the reply ('sent at node X'); once the harness has killed X — before, during or after the sale's commit and application, whichever its signal meets — retry the sale under its key, sell to bob, then to carol, who finds the stock sold out, and read the count. Then write the whole run as the checker's history (T27) and answer phase 2's line."
	| caller a first again read b x sale bobs carols final configuration entries |
	caller := self ports: someClientPorts.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(#('alice' 'bob' 'carol') allSatisfy: [ :each | caller sessionFor: each ]) ifFalse: [ ^ 'no node issued the sessions' ].
	first := caller submit: #replenish: with: #(2) token: 'tm3-gate' as: 'alice' within: 60000.
	first isNil ifTrue: [ ^ 'no node committed the request' ].
	((first at: 2) isCommitted and: [ (first at: 2) result = 2 ]) ifFalse: [ ^ 'unexpected: ' , (first at: 2) kind ].
	a := first first.
	Transcript show: 'committed at node ' , a printString; cr.
	(caller waitUntilGone: a within: 60000) ifFalse: [ ^ 'node ' , a printString , ' did not end' ].
	again := caller submit: #replenish: with: #(2) token: 'tm3-gate' as: 'alice' within: 60000.
	again isNil ifTrue: [ ^ 'no node answered the retry' ].
	read := caller query: #count within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the read' ].
	b := again first.
	Transcript show: 'phase 1: leader ' , a printString , ' ended; retry at node ' , b printString , ': ' , (again at: 2) kind , ', same receipt ' , ((again at: 2) receipt = (first at: 2) receipt) printString , '; read ' , (read at: 2) result printString; cr.
	(caller waitUntilBack: a within: 240000) ifFalse: [ ^ 'node ' , a printString , ' did not come back' ].
	(caller query: #count within: 30000) isNil ifTrue: [ ^ 'no node answered the read before the sale' ].
	x := caller submitWithoutReply: #sellOneFor: with: #('order-a') token: 'order-a' as: 'alice'.
	x isNil ifTrue: [ ^ 'no node took the sale' ].
	Transcript show: 'sent at node ' , x printString; cr.
	(caller waitUntilGone: x within: 60000) ifFalse: [ ^ 'node ' , x printString , ' did not end' ].
	sale := caller submit: #sellOneFor: with: #('order-a') token: 'order-a' as: 'alice' within: 60000.
	sale isNil ifTrue: [ ^ 'no node answered the sale''s retry' ].
	bobs := caller submit: #sellOneFor: with: #('order-b') token: 'order-b' as: 'bob' within: 60000.
	bobs isNil ifTrue: [ ^ 'no node answered bob' ].
	carols := caller submit: #sellOneFor: with: #('order-c') token: 'order-c' as: 'carol' within: 60000.
	carols isNil ifTrue: [ ^ 'no node answered carol' ].
	final := caller query: #count within: 30000.
	final isNil ifTrue: [ ^ 'no node answered the last read' ].
	configuration := TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: aName utf8Encoded) deployment: aName utf8Encoded root: aRootName classes: someNames.
	entries := caller entriesFrom: final first.
	entries isNil ifTrue: [ ^ 'node ' , final first printString , ' gave no entries' ].
	caller writeHistory: 'tm3-decisive' configuration: configuration entries: entries.
	^ 'phase 2: leader ' , x printString , ' ended after a lost reply; retry at node ' , sale first printString , ': ' , (self outcomeOf: (sale at: 2)) , '; bob ' , (self outcomeOf: (bobs at: 2)) , '; carol ' , (self outcomeOf: (carols at: 2)) , '; read ' , (final at: 2) result printString
]

{ #category : #'the gate' }
TesseraNodeCaller class >> outcomeOf: aResponse [
	"A recorded outcome in a few words: 'committed <result>', 'rejected', or the response's kind."
	aResponse isCommitted ifTrue: [ ^ 'committed ' , aResponse result printString ].
	aResponse isRejected ifTrue: [ ^ 'rejected' ].
	^ aResponse kind asString
]

{ #category : #delivering }
TesseraNodeCaller >> attemptFor: aSelector with: someArguments token: aToken as: aCallerName [
	"A fresh attempt of a keyed request under aCallerName's session and aToken: a new attempt ID for each delivery (§1.4)."
	attempts := attempts + 1.
	^ TesseraNodeClient attemptFor: facts send: aSelector with: someArguments caller: aCallerName statement: (sessions at: aCallerName) token: aToken attempt: attempts
]

{ #category : #delivering }
TesseraNodeCaller >> submit: aSelector with: someArguments token: aToken as: aCallerName within: someMillis [
	"Deliver a keyed request of the send form to the root, under aCallerName's session and aToken, to the nodes in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome — committed, rejected, a request ID conflict, a retired request (TM4's slice 4c) —: { node. response }; nil when none does in someMillis."
	| var node deadline |
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | attempt response |
		attempt := self attemptFor: aSelector with: someArguments token: aToken as: aCallerName.
		response := self deliver: [ :client | client submit: attempt ] operation: #submit: request: attempt to: node.
		(response notNil and: [ #(#committed #rejected #requestIdConflict #retiredRequest) includes: response kind ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		node := self nodeAfter: node response: response.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #delivering }
TesseraNodeCaller >> submitWithoutReply: aSelector with: someArguments token: aToken as: aCallerName [
	"Send a keyed request to the node that answered last with authority, and close its connection without reading the answer: §8's lost reply. The node runs the delivery all the same. Recorded as an invocation and a dropped reply; answers the node, or nil when no connection is made."
	| node attempt client id |
	node := leader ifNil: [ 1 ].
	attempt := self attemptFor: aSelector with: someArguments token: aToken as: aCallerName.
	client := TesseraNodeClient connectToPort: (ports at: node).
	client isNil ifTrue: [ ^ nil ].
	deliveries := deliveries + 1.
	id := deliveries.
	history add: { self now. #invoke. id. node. #submit:. attempt } asReadOnlyCopy.
	[ [ client send: (TesseraWire submit: attempt) ] on: NetError do: [ :e | e return: nil ] ] ensure: [ client close ].
	history add: { self now. #dropped. id } asReadOnlyCopy.
	^ node
]

{ #category : #delivering }
TesseraNodeCaller >> waitUntilBack: aNode within: someMillis [
	"Whether node aNode answers its facts with the root within someMillis, its replica holding the home again; its return, once seen, is noted as a fault for the reader of the history."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | told |
		told := self ask: [ :client | client hello ] at: aNode.
		(told notNil and: [ (told at: 3) notNil ]) ifTrue: [
			faults add: { self now. #fault. #restart. aNode } asReadOnlyCopy.
			^ true ].
		SystemClock sleepMillis: 200 ].
	^ false
]

{ #category : #'the authority''s outages' }
TesseraNodeCaller class >> commitsWithPorts: someClientPorts deployment: aName root: aRootName classes: someNames [
	"TM4's slice 4f4, the caller's side of the identity authority's outages across processes (§7.2 L2382–L2386): once a node tells the root and alice's session is issued, a new request every 100 ms — replenish the stock by one under a token of its own, its answer awaited for 2 s at most — each written as 'commit <ms>' or 'unanswered <ms>', <ms> my clock; every 2 s a new session for bob, written 'session <ms> <id>' or 'no session <ms>'. Runs until its process ends."
	| caller var count var sessionAt |
	caller := self ports: someClientPorts.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	[ caller sessionFor: 'alice' ] whileFalse: [ SystemClock sleepMillis: 200 ].
	Transcript show: 'caller ready'; cr.
	count := 0.
	sessionAt := caller now - 2000.
	[ true ] whileTrue: [ | answer |
		count := count + 1.
		answer := caller submit: #replenish: with: #(1) token: 'outage-' , count printString as: 'alice' within: 2000.
		Transcript show: ((answer notNil and: [ (answer at: 2) isCommitted ]) ifTrue: [ 'commit ' ] ifFalse: [ 'unanswered ' ]) , caller now printString; cr.
		caller now - sessionAt >= 2000 ifTrue: [
			sessionAt := caller now.
			Transcript show: ((caller sessionFor: 'bob')
				ifTrue: [ 'session ' , caller now printString , ' ' , (caller sessionNumberOf: 'bob') printString ]
				ifFalse: [ 'no session ' , caller now printString ]); cr ].
		SystemClock sleepMillis: 100 ]
]

{ #category : #delivering }
TesseraNodeCaller >> sessionNumberOf: aCallerName [
	"The number of aCallerName's last session (sessionFor:), as its statement of issuance names it."
	^ (TesseraStatement fromSigned: (sessions at: aCallerName)) body first
]
