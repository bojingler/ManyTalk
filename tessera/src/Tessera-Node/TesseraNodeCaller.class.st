"I am a caller of a group of TESSERA nodes, in a process of its own granted their client ports (ports, by node id) and the identity authority's, and I keep what I send and receive as the checker's history (TESSERA's decision T27; tessera/docs/history-format.md).

I speak as the machine whose trust store and keys this process's directories hold (ports:authorityPort:), over channels (§6.5.4; TM7's slice 7d). The machine is certified for several callers, each a role of its own: what one caller asks goes over a channel in that caller's role, to the authority (sessionFor:, closeAtAuthority:, a channel each time) and to the nodes (clientTo:as:, a channel for each caller and node, kept until it breaks or its credentials are behind); what concerns no caller, in the role of the first (callers). The deployment's facts, asked of the authority once (deployment), name the nodes' machines and give the configuration that the nodes built (configurationOf:root:classes:).

Every delivery (deliver:operation:request:to:as:) is recorded as an invocation at its node once there is a channel to it, and the answer, when one comes, as its reply; a delivery that finds no node is not recorded, since nothing reached the group. One sent on a channel whose other end had just gone stays an invocation without a reply, which the checker reads as it is: nobody knows what became of it. factsWithin: and sessionFor: ask for the home's facts and a caller's session (not recorded; sessions holds one statement per caller's name). submit:with:token:as:within: delivers a keyed request to the node that answered last with authority, then to the others in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome; query:within: a strict query of the root until a node reads it; leader is the node that answered last with authority. submitWithoutReply:with:token:as: sends a request there and closes its channel without reading the answer: §8's lost reply, recorded as an invocation and a dropped reply. waitUntilGone:within: and waitUntilBack:within: note, for the reader, the end and the return of a node they see. writeHistory:configuration:entries: writes the history on the Transcript between a line '>>> tessera-history <name>' and a line '<<< tessera-history': the header from the deployment's configuration, my events in the order I saw them, then the committed entries a node gave (entriesFrom:), which it gives where it was told to (TesseraNodeMain givesEvidence:). A run whose nodes compact their logs collects the committed entries while it runs (collectEntriesFrom:, collected, merged by index), so that the history holds the whole log although a node's log begins after its base (TM4's slice 4g).

My machine's credential is refreshed when I find the channels refused (refresh, keeper:; slice 7g): I run no loop that would hear of it. Where a home cannot verify my session (SessionUnverified), because the floor refuses the credential that signed its statement, the authority states it anew (attestSessionOf:; §6.5.5, 'Re-attestation'), and the request goes out again under its key; attestations counts these.

The gate cases are class-side, each one's harness in crates/manytalk/tests/tessera_nodes.rs: decisiveCaseWithPorts:… TM3's gate, commitsWithPorts:authorityPort: the authority's outages, retirementCaseWithPorts:… a key that completes, retires and is answered retiredRequest and a session closed at the authority, stagingCaseWithPorts:… TM5's staging, drainCaseWithPorts:… §7.3's drain test, floorCaseWithPorts:… a credential floor that rises under load; and in crates/manytalk/tests/tessera_relay.rs relayCaseWithPorts:…, a relay in the path, which the cases of tessera_gate.rs use too, beside crowdAt:ports:authorityPort:, callers that fill a node's pool, and slowPathCaseWithPorts:…, a node that needs a checkpoint over a slow path. tessera/tools/machines_run.py plays the decisive, the relay's and the slow path's cases on several machines. A port I am given is a place (TesseraConnections).

Several homes (TM5's slice 5i3, T52): atHome: names the home my deliveries go to from then on (TesseraNodeClient home:; home, nil for a node's first home), and my facts are then that home's, kept by home once factsWithin: has told them (homeFacts). Every invocation I record names its home, so that the run's history can be written in the format's version 3 (writeHistory:configurations:entries:). A request may declare objects of other homes for reading (submit:with:reading:token:as:within:, submitWithoutReply:with:reading:token:as:), its binding then carrying them (§1.2 rule 2); query:with:within: reads with arguments."
Class {
	#name : #TesseraNodeCaller,
	#superclass : #IdentityObject,
	#instVars : [ 'ports', 'connections', 'authorityMachine', 'authorityPort', 'deployment', 'clients', 'facts', 'sessions', 'leader', 'history', 'faults', 'deliveries', 'attempts', 'attestations', 'origin', 'collected', 'home', 'homeFacts', 'keeper', 'refreshedAt' ],
	#category : 'Tessera-Node'
}

{ #category : #delivering }
TesseraNodeCaller >> ask: aBlock at: aNode [
	"aBlock's answer over a channel to node aNode in the role of my first caller, naming my home where I was told one (atHome:), not recorded; nil when no channel opens, it breaks, or the node refuses the delivery."
	| client |
	client := self clientTo: aNode as: self callers first.
	client isNil ifTrue: [ ^ nil ].
	^ self asking: client do: aBlock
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
	"Ask the nodes in turn for the facts of my home until one whose replica holds the root tells them, kept for that home when I was told one (atHome:); whether one did within someMillis."
	| var node deadline |
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | told |
		told := self ask: [ :client | client hello ] at: node.
		(told notNil and: [ (told at: 3) notNil ]) ifTrue: [
			facts := told.
			home isNil ifFalse: [ homeFacts at: home put: told ].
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
	"The run as the checker's history (TesseraHistoryWriter), in the format's version 5 (slice 5q; version 2 until then): the header from aConfiguration, my events and the faults I saw in the order I saw them, then someEntries, the group's committed log."
	^ self historyLinesFor: aConfiguration entries: someEntries version: 5
]

{ #category : #delivering }
TesseraNodeCaller >> nodeAfter: aNode response: aResponse [
	"The node a redirect names, else the next one in turn."
	^ (self namedIn: aResponse) ifNil: [ aNode \\ ports size + 1 ]
]

{ #category : #delivering }
TesseraNodeCaller >> namedIn: aResponse [
	"The node that aResponse names as the leader, a redirect with a hint (§2.3); else nil."
	(aResponse notNil and: [ aResponse kind = #redirect and: [ aResponse text isInteger and: [ aResponse text between: 1 and: ports size ] ] ]) ifTrue: [ ^ aResponse text ].
	^ nil
]

{ #category : #delivering }
TesseraNodeCaller >> firstNode [
	"The node that a request goes to first: the one that answered last with authority, else node 1. Beginning at node 1 each time cost a redirect for every request while another node led, and a deadline for every one while node 1 was out of reach."
	^ leader ifNil: [ 1 ]
]

{ #category : #delivering }
TesseraNodeCaller >> follows: aResponse from: aNode after: aBoolean [
	"Whether the delivery after aResponse of node aNode goes at once, since it names another node to go to, and not after a pause; aBoolean tells whether the one that got aResponse went at once itself. A second redirect in a row waits: while a leader is elected two nodes can name each other."
	| named |
	aBoolean ifTrue: [ ^ false ].
	named := self namedIn: aResponse.
	^ named notNil and: [ named ~= aNode ]
]

{ #category : #delivering }
TesseraNodeCaller >> pause [
	"What lies between two deliveries of a request that no node has answered."
	SystemClock sleepMillis: 100
]

{ #category : #accessing }
TesseraNodeCaller >> now [
	"Milliseconds since I was made, the events' time, for the reader: on the continuous clock, which the non-production journal's process notes its calls by (noteCallsOfJournal:at:), so that the processes of one machine share one time line (hood item H13; TM6's slice 6k2)."
	^ (SystemClock continuousMicros - origin) // 1000
]

{ #category : #delivering }
TesseraNodeCaller >> query: aSelector within: someMillis [
	"A strict query of the root without arguments (query:with:within:)."
	^ self query: aSelector with: #() within: someMillis
]

{ #category : #delivering }
TesseraNodeCaller >> sessionFor: aCallerName [
	"A session's statement for aCallerName, asked of the identity authority in that caller's own role and kept for its requests; whether the authority issued one, which it does not while it is down (TM4's slice 4f4)."
	| issued |
	issued := self askAuthority: [ :client | client sessionFor: aCallerName ] as: aCallerName.
	issued isNil ifTrue: [ ^ false ].
	sessions at: aCallerName put: issued.
	^ true
]

{ #category : #delivering }
TesseraNodeCaller >> sessionsFor: someCallerNames within: someMillis [
	"A session for each of someCallerNames (sessionFor:), asked for again until the authority issued it; whether it issued every one within someMillis. On a busy machine a channel to it does not always open within its deadline, which says nothing of the authority; a session that was issued and whose answer was lost stays unused."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	^ someCallerNames allSatisfy: [ :each | | var issued |
		issued := self sessionFor: each.
		[ issued or: [ SystemClock monotonicMillis >= deadline ] ] whileFalse: [
			SystemClock sleepMillis: 200.
			issued := self sessionFor: each ].
		issued ]
]

{ #category : #delivering }
TesseraNodeCaller >> waitUntilGone: aNode within: someMillis [
	"Whether node aNode stops taking connections within someMillis; its end, once seen, is noted as a fault for the reader of the history, and my channels to it are closed. A bare connection, closed as soon as it is made, says no more than that somebody listens."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | socket |
		socket := TesseraConnections connectAt: (ports at: aNode) millis: 1000.
		socket isNil ifTrue: [
			faults add: { self now. #fault. #crash. aNode } asReadOnlyCopy.
			self closeChannelsTo: aNode.
			^ true ].
		socket close.
		SystemClock sleepMillis: 100 ].
	^ false
]

{ #category : #history }
TesseraNodeCaller >> writeHistory: aName configuration: aConfiguration entries: someEntries [
	"Write the run's history in the format's version 5 (slice 5q; version 2 until then; writeHistory:configuration:entries:version:)."
	^ self writeHistory: aName configuration: aConfiguration entries: someEntries version: 5
]

{ #category : #'the gate' }
TesseraNodeCaller class >> decisiveCaseWithPorts: someClientPorts authorityPort: aPort root: aRootName classes: someNames [
	"TM3's gate, the caller's side: TESSERA §8's decisive case across processes, in two phases, the harness killing and restarting nodes on my Transcript's lines. Phase 1: replenish the stock by two under one key at the leader A ('committed at node A'); once the harness has killed A, retry the key at the nodes that remain and read the count ('phase 1: …'). Phase 2, once the harness has restarted A and its replica holds the home: sell one item to alice at the leader X and lose the reply ('sent at node X'); once the harness has killed X — before, during or after the sale's commit and application, whichever its signal meets — retry the sale under its key, sell to bob, then to carol, who finds the stock sold out, and read the count. Then write the whole run as the checker's history (T27) and answer phase 2's line."
	| caller a first again read b x sale bobs carols final configuration entries |
	caller := self ports: someClientPorts authorityPort: aPort.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionsFor: #('alice' 'bob' 'carol') within: 60000) ifFalse: [ ^ 'the authority issued no sessions' ].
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
	configuration := caller configurationOf: 1 root: aRootName classes: someNames.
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
	"A fresh attempt of a keyed request under aCallerName's session and aToken, declaring nothing: a new attempt ID for each delivery (§1.4)."
	^ self attemptFor: aSelector with: someArguments reading: #() token: aToken as: aCallerName
]

{ #category : #delivering }
TesseraNodeCaller >> submit: aSelector with: someArguments token: aToken as: aCallerName within: someMillis [
	"Deliver a keyed request of the send form to the root, declaring nothing (submit:with:reading:token:as:within:)."
	^ self submit: aSelector with: someArguments reading: #() token: aToken as: aCallerName within: someMillis
]

{ #category : #'the gate' }
TesseraNodeCaller >> submitWithoutReply: aSelector with: someArguments token: aToken as: aCallerName [
	"Send a keyed request declaring nothing to the node that answered last with authority, without reading the answer (submitWithoutReply:with:reading:token:as:)."
	^ self submitWithoutReply: aSelector with: someArguments reading: #() token: aToken as: aCallerName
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

{ #category : #delivering }
TesseraNodeCaller >> sessionNumberOf: aCallerName [
	"The number of aCallerName's last session (sessionFor:), as its statement of issuance names it."
	^ (TesseraStatement fromSigned: (sessions at: aCallerName)) body first
]

{ #category : #history }
TesseraNodeCaller >> collectEntriesFrom: aNode [
	"Keep the committed entries node aNode gives after those kept unbroken from the first (entriesFrom:after:), merged by index, so that entries a compaction later drops stay in the history (TM4's slice 4g); answers how many are kept."
	| var kept entries |
	kept := 0.
	[ collected includesKey: kept + 1 ] whileTrue: [ kept := kept + 1 ].
	entries := self entriesFrom: aNode after: kept.
	entries isNil ifFalse: [ entries do: [ :each | collected at: each index ifAbsentPut: [ each ] ] ].
	^ collected size
]

{ #category : #history }
TesseraNodeCaller >> collectedEntries [
	"Every committed entry kept so far (collectEntriesFrom:), in index order; nil when the kept entries do not run unbroken from the first, a compaction having dropped some before they were fetched."
	| indexes |
	indexes := collected keys asArray sorted: [ :a :b | a <= b ].
	(indexes isEmpty or: [ indexes first = 1 and: [ indexes last = indexes size ] ]) ifFalse: [ ^ nil ].
	^ (indexes collect: [ :each | collected at: each ]) asArray
]

{ #category : #history }
TesseraNodeCaller >> historyLinesFor: aConfiguration entries: someEntries version: anInteger [
	"The run as the checker's history in the format's version anInteger, with no test recipient (historyLinesFor:entries:version:recipient:)."
	^ self historyLinesFor: aConfiguration entries: someEntries version: anInteger recipient: nil
]

{ #category : #history }
TesseraNodeCaller >> writeHistory: aName configuration: aConfiguration entries: someEntries version: anInteger [
	"Write the run's history with no test recipient (writeHistory:configuration:entries:version:recipient:)."
	^ self writeHistory: aName configuration: aConfiguration entries: someEntries version: anInteger recipient: nil
]

{ #category : #history }
TesseraNodeCaller >> collectedSummary [
	"For a reader: how many entries of each type the log kept so far holds, and its last index, as 'type count, …; last index'."
	| counts |
	counts := Dictionary new.
	collected do: [ :each | counts at: each type put: (counts at: each type ifAbsent: [ 0 ]) + 1 ].
	^ (((counts keys asArray sorted: [ :a :b | a <= b ]) collect: [ :each | each asString , ' ' , (counts at: each) printString ])
		inject: '' into: [ :all :each | all isEmpty ifTrue: [ each ] ifFalse: [ all , ', ' , each ] ])
		, '; last index ' , (collected isEmpty ifTrue: [ 0 ] ifFalse: [ collected keys inject: 0 into: [ :most :each | most max: each ] ]) printString
]

{ #category : #history }
TesseraNodeCaller >> entriesFrom: aNode after: anIndex [
	"The committed entries after index anIndex as node aNode's replica has them (TesseraNodeClient entriesFrom:); nil when it gives none."
	^ self ask: [ :client | client entriesFrom: anIndex + 1 ] at: aNode
]

{ #category : #'the staging' }
TesseraNodeCaller class >> outcomeOfPair: aPairOrNil [
	"outcomeOf: the response of a pair { node. response } that submit:… answered, or 'none' for nil."
	aPairOrNil isNil ifTrue: [ ^ 'none' ].
	^ self outcomeOf: (aPairOrNil at: 2)
]

{ #category : #'the staging' }
TesseraNodeCaller class >> stagingCaseWithPorts: someClientPorts authorityPort: aPort homes: someHomes [
	"TM5's slice 5i3, the caller's side of staging across processes (§1.2 rules 2 to 5; T52): a group of two homes on three nodes, someHomes { rootName. classNames } each as the nodes run them (TesseraNodeMain homes:), two shops (shop-1). At the first home alice publishes an item deeply immutable (§1.1.3); at the second, three requests that stock widgets each declare for reading an object of another home, which the leader stages before it admits them: the published item, fetched from its node's own replica of the first home; an OID of the first home's reservation under which nothing is published, observed there; an OID of a home the authority never issued, looked up at the authority's process. None sends to what it declares, so each commits (§1.1.1, 'A reference under which nothing is published'). Then bob's request declaring the item is sent to the leader and its reply lost, and the harness kills the leader on my line 'sent at node <n>', wherever its staging or its commit stands (§8); the retry commits once. The run's history goes out in the format's version 3, the header's homes built from the deployment's facts the authority's process answers."
	| caller configurations first second published item unpublished unheld staged observed lookedUp x gadget gadgets widgets entries |
	caller := self ports: someClientPorts authorityPort: aPort.
	configurations := ((1 to: someHomes size) collect: [ :index | caller configurationOf: index root: (someHomes at: index) first classes: ((someHomes at: index) at: 2) ]) asArray.
	first := configurations first home.
	second := (configurations at: 2) home.
	configurations do: [ :each |
		caller atHome: each home.
		(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root of home ' , each home printString ] ].
	(caller sessionsFor: #('alice' 'bob') within: 60000) ifFalse: [ ^ 'the authority issued no sessions' ].
	caller atHome: first.
	published := caller submit: #publishNew:count: with: #('catalogue' 1) token: 'publish' as: 'alice' within: 60000.
	(published notNil and: [ (published at: 2) isCommitted ]) ifFalse: [ ^ 'the publication: ' , (self outcomeOfPair: published) ].
	item := TesseraQualifiedReference timeline: 1 oid: (published at: 2) result oid.
	unpublished := TesseraQualifiedReference timeline: 1 oid: (TesseraOids oidOfHome: first serial: configurations first highSerial).
	unheld := TesseraQualifiedReference timeline: 1 oid: (TesseraOids oidOfHome: second + 50 serial: 1).
	caller atHome: second.
	staged := caller submit: #stock:count: with: #('widget' 2) reading: { item } token: 'staged' as: 'alice' within: 60000.
	observed := caller submit: #stock:count: with: #('widget' 1) reading: { unpublished } token: 'observed' as: 'alice' within: 60000.
	lookedUp := caller submit: #stock:count: with: #('widget' 1) reading: { unheld } token: 'looked-up' as: 'alice' within: 60000.
	x := caller submitWithoutReply: #stock:count: with: #('gadget' 1) reading: { item } token: 'gadget' as: 'bob'.
	x isNil ifTrue: [ ^ 'no node took the gadget' ].
	Transcript show: 'sent at node ' , x printString; cr.
	(caller waitUntilGone: x within: 60000) ifFalse: [ ^ 'node ' , x printString , ' did not end' ].
	gadget := caller submit: #stock:count: with: #('gadget' 1) reading: { item } token: 'gadget' as: 'bob' within: 60000.
	gadget isNil ifTrue: [ ^ 'no node answered the gadget''s retry' ].
	gadgets := caller query: #countOf: with: #('gadget') within: 30000.
	widgets := caller query: #countOf: with: #('widget') within: 30000.
	(gadgets isNil or: [ widgets isNil ]) ifTrue: [ ^ 'no node answered the reads' ].
	entries := caller entriesFrom: widgets first.
	entries isNil ifTrue: [ ^ 'node ' , widgets first printString , ' gave no entries' ].
	caller writeHistory: 'tm5-staging' configurations: configurations entries: entries.
	^ 'staging: staged read ' , (self outcomeOfPair: staged) , '; observation ' , (self outcomeOfPair: observed) , '; lookup ' , (self outcomeOfPair: lookedUp) , '; leader ' , x printString , ' ended after a lost reply; retry at node ' , gadget first printString , ': ' , (self outcomeOfPair: gadget) , '; read gadget ' , (gadgets at: 2) result printString , ', widget ' , (widgets at: 2) result printString
]

{ #category : #delivering }
TesseraNodeCaller >> atHome: aHome [
	"Deliver to home aHome from now on, naming it in every delivery (TesseraNodeClient home:; nil: none, a node's first home), my facts then that home's once factsWithin: has told them (TM5's slice 5i3)."
	home := aHome.
	home isNil ifFalse: [ facts := homeFacts at: home ifAbsent: [ nil ] ]
]

{ #category : #delivering }
TesseraNodeCaller >> attemptFor: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName [
	"A fresh attempt of a keyed request under aCallerName's session and aToken, its binding declaring someReferences (TesseraQualifiedReference each) for reading (§1.2 rule 2): a new attempt ID for each delivery (§1.4)."
	attempts := attempts + 1.
	^ TesseraNodeClient attemptFor: facts send: aSelector with: someArguments reading: someReferences caller: aCallerName statement: (sessions at: aCallerName) token: aToken attempt: attempts
]

{ #category : #delivering }
TesseraNodeCaller >> homeId [
	"The home my deliveries go to: the one I was told (atHome:), else the one my facts name; nil before either."
	home isNil ifFalse: [ ^ home ].
	facts isNil ifTrue: [ ^ nil ].
	^ facts at: 2
]

{ #category : #delivering }
TesseraNodeCaller >> query: aSelector with: someArguments within: someMillis [
	"A strict query of the root with someArguments delivered to the node that answered last with authority, then to the others in turn, following redirects, until one reads it (§2.3): { node. response }; nil when none does in someMillis."
	| bytes var node var followed deadline |
	bytes := TesseraNodeClient queryFor: facts send: aSelector with: someArguments.
	node := self firstNode.
	followed := false.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | response |
		response := self deliver: [ :client | client query: bytes references: #() ] operation: #query: request: bytes to: node as: self callers first.
		(response notNil and: [ response kind = #read ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		followed := self follows: response from: node after: followed.
		node := self nodeAfter: node response: response.
		followed ifFalse: [ self pause ] ].
	^ nil
]

{ #category : #delivering }
TesseraNodeCaller >> submit: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName within: someMillis [
	"Deliver a keyed request of the send form to the root, its binding declaring someReferences for reading, under aCallerName's session and aToken, to the node that answered last with authority, then to the others in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome — committed, rejected, a request ID conflict, a retired request (TM4's slice 4c) —: { node. response }; nil when none does in someMillis."
	| var node var followed deadline |
	node := self firstNode.
	followed := false.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | attempt response |
		attempt := self attemptFor: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName.
		response := self deliver: [ :client | client submit: attempt ] operation: #submit: request: attempt to: node as: aCallerName.
		(response notNil and: [ #(#committed #rejected #requestIdConflict #retiredRequest) includes: response kind ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		(self isUnattested: response) ifTrue: [ self attestSessionOf: aCallerName ].
		followed := self follows: response from: node after: followed.
		node := self nodeAfter: node response: response.
		followed ifFalse: [ self pause ] ].
	^ nil
]

{ #category : #'the gate' }
TesseraNodeCaller >> submitWithoutReply: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName [
	"Send a keyed request, its binding declaring someReferences for reading, to the node that answered last with authority, naming my home where I was told one, and close its channel without reading the answer: §8's lost reply. The node runs the delivery all the same. Recorded as an invocation and a dropped reply; answers the node, or nil when no channel opens."
	| node attempt client id |
	node := leader ifNil: [ 1 ].
	attempt := self attemptFor: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName.
	client := self clientTo: node as: aCallerName.
	client isNil ifTrue: [ ^ nil ].
	client home: home.
	deliveries := deliveries + 1.
	id := deliveries.
	history add: { self now. #invoke. id. node. #submit:. attempt. self homeId } asReadOnlyCopy.
	[ [ client send: (TesseraWire submit: attempt) ] on: NetError do: [ :e | e return: nil ] ] ensure: [ client close ].
	history add: { self now. #dropped. id } asReadOnlyCopy.
	^ node
]

{ #category : #history }
TesseraNodeCaller >> writeHistory: aName configurations: someConfigurations entries: someEntries [
	"Write the run's history of several homes on the Transcript between a line '>>> tessera-history aName' and a line '<<< tessera-history', in the format's version 5 (slice 5q; version 3 from TM5's slice 5i3 until then): the header's group with its homes from someConfigurations, in the order the homes opened, every invocation naming its home."
	Transcript show: '>>> tessera-history ' , aName; cr.
	((TesseraHistoryWriter new version: 5; yourself) linesFor: history asArray log: faults asArray entries: someEntries configurations: someConfigurations voters: ports size) do: [ :line | Transcript show: line; cr ].
	Transcript show: '<<< tessera-history'; cr
]

{ #category : #history }
TesseraNodeCaller >> includesRange: aCode of: aSessionNumber [
	"Whether the entries kept so far hold a record of aCode — 78, a certified range's closure (RSC), or 92, a retired range (SRR) — whose range [low, high], its third and fourth fields, holds aSessionNumber."
	^ collected values anySatisfy: [ :each | | record |
		record := TesseraTce decode: each payload.
		record first = aCode and: [ aSessionNumber between: (record at: 3) and: (record at: 4) ] ]
]

{ #category : #history }
TesseraNodeCaller >> noteReservationsIn: someEntries [
	"The history's reservation events (the format's version 6) for the further ranges, numbered 2 or later, that the homes took, from their rangeReservation entries (RSV [79, home, kind, incarnation, number, low, high]): a caller across processes does not see the authority reserve them, and a range a home never took holds no OID or effect ID that the history names. Each is noted at time 0, as made before anything the run did with it."
	someEntries do: [ :each | | record |
		record := TesseraTce decode: each payload.
		(record first = 79 and: [ (record at: 5) >= 2 ]) ifTrue: [
			faults add: { 0. #reservation. record at: 2. #(#oids #effectIds) at: (record at: 3). record at: 5. record at: 6. record at: 7 } asReadOnlyCopy ] ]
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> retirementCaseWithPorts: someClientPorts authorityPort: aPort root: aRootName classes: someNames scaled: someIntervals [
	"TM4's slice 4g's retirement across processes (§1.5 'Retirement', §1.4 rule 2): alice's request commits, its key is retried until it is answered retiredRequest, without running, and once more under another binding; the nodes run a gate run's scaled intervals { tickMicros. retireMicros. inclusionLagMicros. certificationMicros }, and the committed log every node gives is kept every 100 ms, so that the prefix a qualifying checkpoint lets the nodes drop is fetched before they drop it. With it TM6's slice 6k's session closed at the identity authority and compacted across processes (§1.5 L834, L857 to L882; ending the profile's difference 21): bob, whose session holds one completion, closes it at the authority's process on aPort; the home's leader learns of it from its own request for certification, at the interval someIntervals' fourth names, closes the certified range (closeRange) and, once T_retire has been credited since the range's inclusion and bob's completion is retired, compacts it to a retired range (compactRange). The caller waits for both, the retired key and the retired range, for four times T_retire at most, and writes the history in the format's version 10, its reservation events from the log (noteReservationsIn:)."
	| caller |
	caller := self ports: someClientPorts authorityPort: aPort.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionsFor: #('alice') within: 60000) ifFalse: [ ^ 'the authority issued no session' ].
	(caller sessionsFor: #('bob') within: 60000) ifFalse: [ ^ 'the authority issued no session to bob' ].
	^ self keepingLogWithPorts: someClientPorts authorityPort: aPort during: [ :log | self retirementOf: caller log: log root: aRootName classes: someNames scaled: someIntervals ]
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> retirementOf: caller log: aQueue root: aRootName classes: someNames scaled: someIntervals [
	"What retirementCaseWithPorts:… does once its callers have their sessions; the log comes into aQueue."
	| first bobs bobSession closed var deadline var retired var ranged var last again read configuration entries |
	first := caller submit: #replenish: with: #(2) token: 'tm4-retire' as: 'alice' within: 60000.
	first isNil ifTrue: [ ^ 'no node committed the request' ].
	(first at: 2) isCommitted ifFalse: [ ^ 'unexpected: ' , (first at: 2) kind ].
	bobs := caller submit: #replenish: with: #(1) token: 'tm6-bob' as: 'bob' within: 60000.
	(bobs notNil and: [ (bobs at: 2) isCommitted ]) ifFalse: [ ^ 'bob''s request did not commit' ].
	bobSession := caller sessionNumberOf: 'bob'.
	closed := caller closeAtAuthority: 'bob'.
	closed isNil ifTrue: [ ^ 'the authority did not close bob''s session' ].
	Transcript show: 'committed at node ' , first first printString , '; bob''s session ' , bobSession printString , ' closed at the authority'; cr.
	deadline := SystemClock monotonicMillis + ((someIntervals at: 2) // 1000 * 4).
	retired := nil.
	ranged := false.
	last := nil.
	[ (retired isNil or: [ ranged not ]) and: [ SystemClock monotonicMillis < deadline ] ] whileTrue: [
		SystemClock sleepMillis: 2000.
		caller takeEntriesFrom: aQueue.
		ranged := caller includesRange: 92 of: bobSession.
		retired isNil ifTrue: [ | response |
			response := caller submit: #replenish: with: #(2) token: 'tm4-retire' as: 'alice' within: 10000.
			response isNil ifFalse: [ last := (response at: 2) kind ].
			(response notNil and: [ (response at: 2) kind = #retiredRequest ]) ifTrue: [ retired := response ] ] ].
	retired isNil ifTrue: [ ^ 'the key did not retire within four times T_retire; the last answer ' , last printString , '; the log kept: ' , caller collectedSummary ].
	ranged ifFalse: [
		^ 'bob''s session was not compacted within four times T_retire: closed by range '
			, (caller includesRange: 78 of: bobSession) printString , '; the log kept: ' , caller collectedSummary ].
	again := caller submit: #replenish: with: #(5) token: 'tm4-retire' as: 'alice' within: 30000.
	again isNil ifTrue: [ ^ 'no node answered the retry under another binding' ].
	read := caller query: #count within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the read' ].
	deadline := SystemClock monotonicMillis + 30000.
	[ (caller takeEntriesFrom: aQueue) >= (read at: 2) revision or: [ SystemClock monotonicMillis >= deadline ] ] whileFalse: [ SystemClock sleepMillis: 50 ].
	entries := caller collectedEntries.
	(entries isNil or: [ entries size < (read at: 2) revision ]) ifTrue: [
		^ 'this caller''s copy of the log has a gap: a compaction dropped entries before they were fetched; the log kept: ' , caller collectedSummary , ', the read at revision ' , (read at: 2) revision printString ].
	configuration := TesseraNodeMain scale: (caller configurationOf: 1 root: aRootName classes: someNames) by: someIntervals.
	caller noteReservationsIn: entries.
	caller writeHistory: 'tm6-retirement' configuration: configuration entries: entries version: 10.
	^ 'retirement: retried at node ' , retired first printString , ': ' , (retired at: 2) kind , ' ' , (retired at: 2) disposition printString
		, '; under another binding: ' , (again at: 2) kind , ' ' , (again at: 2) disposition printString
		, '; read ' , (read at: 2) result printString
		, '; bob''s session ' , bobSession printString , ' closed by range and compacted'
		, '; T_retire ' , ((someIntervals at: 2) // 1000000) printString , ' s, certification every ' , ((someIntervals at: 4) // 1000000) printString , ' s'
]

{ #category : #delivering }
TesseraNodeCaller >> submitOrRefusal: aSelector with: someArguments token: aToken as: aCallerName within: someMillis [
	"Deliver a keyed request declaring nothing as submit:with:reading:token:as:within: does, until one node answers with a recorded outcome or refuses to admit it (NotAdmitted, §6.2: the outbox quota reached, TM6's slice 6k2): { node. response }; nil when none does in someMillis."
	| var node var followed deadline |
	node := self firstNode.
	followed := false.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | attempt response |
		attempt := self attemptFor: aSelector with: someArguments reading: #() token: aToken as: aCallerName.
		response := self deliver: [ :client | client submit: attempt ] operation: #submit: request: attempt to: node as: aCallerName.
		(response notNil and: [ #(#committed #rejected #requestIdConflict #retiredRequest) includes: response kind ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		(response notNil and: [ response kind = #notAdmitted and: [ response text asString = 'OutboxBacklogExceeded' ] ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		followed := self follows: response from: node after: followed.
		node := self nodeAfter: node response: response.
		followed ifFalse: [ self pause ] ].
	^ nil
]

{ #category : #history }
TesseraNodeCaller >> compactedItems [
	"How many distinct outbox items the entries kept so far show compacted: the effect IDs that outbox controls (OBC [93, home, changes], each change [effectId, code, attempt, evidence]) name with code 5 (TM6's slice 6k2)."
	| ids |
	ids := Set new.
	collected do: [ :each |
		each type = #outboxControl ifTrue: [ | record |
			record := TesseraTce decode: each payload.
			record first = 93 ifTrue: [ (record at: 3) do: [ :change | (change at: 2) = 5 ifTrue: [ ids add: change first ] ] ] ] ].
	^ ids size
]

{ #category : #history }
TesseraNodeCaller >> waitForCompacted: aCount within: someMillis [
	"Whether the entries kept show at least aCount outbox items compacted (compactedItems) within someMillis, the committed entries collected from every node each 100 ms."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ 1 to: ports size do: [ :node | self collectEntriesFrom: node ].
	  self compactedItems >= aCount ifTrue: [ ^ true ].
	  SystemClock monotonicMillis < deadline ] whileTrue: [ SystemClock sleepMillis: 100 ].
	^ false
]

{ #category : #delivering }
TesseraNodeCaller >> waitUntilJournal: aPort is: aBoolean within: someMillis [
	"Whether the non-production journal's process on aPort takes connections (aBoolean true) or refuses them (false) within someMillis, asked every 100 ms (TM6's slice 6k2: the harness kills it and starts it again)."
	| deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ | socket |
	  socket := [ TesseraConnections connectAt: aPort millis: 1000 ] on: NetError do: [ :e | e return: nil ].
	  socket isNil ifFalse: [ socket close ].
	  socket notNil = aBoolean ifTrue: [ ^ true ].
	  SystemClock monotonicMillis < deadline ] whileTrue: [ SystemClock sleepMillis: 100 ].
	^ false
]

{ #category : #history }
TesseraNodeCaller >> historyLinesFor: aConfiguration entries: someEntries version: anInteger recipient: aModeOrNil [
	"The run as the checker's history in the format's version anInteger (TesseraHistoryWriter version:), its test recipient's mode aModeOrNil in the profile where the home dispatches (version 9; TM6's slice 6k2)."
	^ (TesseraHistoryWriter new version: anInteger; recipient: aModeOrNil; yourself) linesFor: history asArray log: faults asArray entries: someEntries configuration: aConfiguration voters: ports size
]

{ #category : #history }
TesseraNodeCaller >> writeHistory: aName configuration: aConfiguration entries: someEntries version: anInteger recipient: aModeOrNil [
	"Write the run's history on the Transcript between a line '>>> tessera-history aName' and a line '<<< tessera-history', in the format's version anInteger with the test recipient's mode aModeOrNil, for a harness to hand to the checker (T27)."
	Transcript show: '>>> tessera-history ' , aName; cr.
	(self historyLinesFor: aConfiguration entries: someEntries version: anInteger recipient: aModeOrNil) do: [ :line | Transcript show: line; cr ].
	Transcript show: '<<< tessera-history'; cr
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> drainCaseWithPorts: someClientPorts authorityPort: aPort journal: aMachineName port: aJournalPort root: aRootName classes: someNames quota: aByteCount [
	"TM6's slice 6k2: §7.3's drain test across processes (L2502 to L2510), its item 4 with the journal's process killed and started again. The nodes dispatch the home's outbox to the non-production journal's process, on the machine aMachineName and the port aJournalPort, under an outbox quota of aByteCount bytes for the home and its group (TesseraNodeMain journal:port:outboxQuota:). A sale's item is registered, dispatched, resolved, acknowledged and compacted; then the harness kills the journal's process (my line 'kill the journal'), and sales are admitted until one is refused NotAdmitted(OutboxBacklogExceeded), against no key (items 1 and 2), while a mutation without effects, a retry answered from its record and a strict read go on (item 3); the harness starts the journal again over its data directory (my line 'restart the journal'), which replays what it recorded; the items drain — registered, dispatched, resolved, compacted — and the refused key commits under its key (item 4). The history, in the format's version 10, holds the journal's calls as its process noted them (noteCallsOfJournal:at:) beside my events and the group's log."
	| caller stock sale var admitted var refused var count mutation retried var read again configuration entries |
	caller := self ports: someClientPorts authorityPort: aPort.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionsFor: #('alice') within: 60000) ifFalse: [ ^ 'the authority issued no session' ].
	stock := caller submit: #replenish: with: #(10) token: 'tm6-drain-stock' as: 'alice' within: 60000.
	(stock notNil and: [ stock last isCommitted ]) ifFalse: [ ^ 'the stock did not commit' ].
	sale := caller submit: #sellOneFor: with: #(1) token: 'tm6-drain-1' as: 'alice' within: 60000.
	(sale notNil and: [ sale last isCommitted ]) ifFalse: [ ^ 'the first sale did not commit' ].
	(caller waitForCompacted: 1 within: 60000) ifFalse: [ ^ 'the first sale''s item was not compacted: ' , caller collectedSummary ].
	Transcript show: 'drain: the first item compacted; kill the journal'; cr.
	(caller waitUntilJournal: aJournalPort is: false within: 60000) ifFalse: [ ^ 'the journal did not end' ].
	admitted := 0.
	refused := nil.
	count := 2.
	[ refused isNil and: [ count <= 7 ] ] whileTrue: [ | answer |
		answer := caller submitOrRefusal: #sellOneFor: with: { count } asReadOnlyCopy token: 'tm6-drain-' , count printString as: 'alice' within: 60000.
		answer isNil ifTrue: [ ^ 'no node answered sale ' , count printString ].
		answer last kind = #notAdmitted
			ifTrue: [ refused := count ]
			ifFalse: [
				answer last isCommitted ifFalse: [ ^ 'sale ' , count printString , ': ' , answer last kind ].
				admitted := admitted + 1.
				count := count + 1 ] ].
	refused isNil ifTrue: [ ^ 'no sale was refused within six' ].
	admitted < 1 ifTrue: [ ^ 'no sale was admitted before the refusal' ].
	mutation := caller submit: #replenish: with: #(1) token: 'tm6-drain-more' as: 'alice' within: 30000.
	(mutation notNil and: [ mutation last isCommitted ]) ifFalse: [ ^ 'a mutation without effects did not commit while the quota was full' ].
	retried := caller submit: #sellOneFor: with: #(2) token: 'tm6-drain-2' as: 'alice' within: 30000.
	(retried notNil and: [ retried last isCommitted ]) ifFalse: [ ^ 'the retry of an admitted sale was not answered from its record' ].
	read := caller query: #count within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the read while the quota was full' ].
	Transcript show: 'drain: the quota reached at sale ' , refused printString , '; restart the journal'; cr.
	(caller waitUntilJournal: aJournalPort is: true within: 300000) ifFalse: [ ^ 'the journal did not come back' ].
	(caller waitForCompacted: admitted + 1 within: 120000) ifFalse: [ ^ 'the items did not drain: ' , caller collectedSummary ].
	again := caller submit: #sellOneFor: with: { refused } asReadOnlyCopy token: 'tm6-drain-' , refused printString as: 'alice' within: 60000.
	(again notNil and: [ again last isCommitted ]) ifFalse: [ ^ 'the refused key did not commit after the drain' ].
	(caller waitForCompacted: admitted + 2 within: 120000) ifFalse: [ ^ 'the refused key''s item did not drain: ' , caller collectedSummary ].
	read := caller query: #count within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the last read' ].
	1 to: someClientPorts size do: [ :node | caller collectEntriesFrom: node ].
	entries := caller collectedEntries.
	entries isNil ifTrue: [ ^ 'this caller''s copy of the log has a gap: ' , caller collectedSummary ].
	(caller noteCallsOfJournal: aMachineName at: aJournalPort) ifFalse: [ ^ 'the journal''s notes could not be read' ].
	configuration := TesseraNodeMain
		dispatch: (caller configurationOf: 1 root: aRootName classes: someNames)
		quota: aByteCount.
	caller noteReservationsIn: entries.
	caller writeHistory: 'tm6-drain' configuration: configuration entries: entries version: 10 recipient: #idempotent.
	^ 'drain: ' , admitted printString , ' sales admitted, sale ' , refused printString , ' refused OutboxBacklogExceeded; a mutation without effects, a retry and a read went on; after the journal''s restart '
		, (admitted + 2) printString , ' items compacted; the refused key committed; read ' , (read at: 2) result printString
]

{ #category : #'instance creation' }
TesseraNodeCaller class >> ports: someClientPorts authorityPort: aPort [
	"A caller of the nodes whose client ports someClientPorts lists by node id, under the identity authority on aPort, as the machine that this process's directories hold (TesseraCredentialKeeper startOn:suite:at:telling:), under TS-1."
	| keeper |
	keeper := TesseraCredentialKeeper startOn: SystemData suite: TesseraSignedSuite new at: aPort telling: [ :why | Transcript show: 'the caller: ' , why; cr ].
	^ (self new setPorts: someClientPorts connections: keeper connections authority: keeper store issuerMachine port: aPort)
		keeper: keeper;
		yourself
]

{ #category : #'the gate' }
TesseraNodeCaller class >> rootAtNode: aNode ports: someClientPorts authorityPort: aPort within: someMillis [
	"Ask node aNode for its facts until its replica holds the root: a line saying whether it does within someMillis."
	^ ((self ports: someClientPorts authorityPort: aPort) waitUntilBack: aNode within: someMillis)
		ifTrue: [ 'root known at node ' , aNode printString ]
		ifFalse: [ 'no root at node ' , aNode printString ]
]

{ #category : #initialization }
TesseraNodeCaller >> setPorts: someClientPorts connections: someConnections authority: aMachineId port: aPort [
	ports := someClientPorts asArray asReadOnlyCopy.
	connections := someConnections.
	authorityMachine := aMachineId.
	authorityPort := aPort.
	clients := Dictionary new.
	sessions := Dictionary new.
	history := OrderedCollection new.
	faults := OrderedCollection new.
	deliveries := 0.
	attempts := 0.
	attestations := 0.
	keeper := nil.
	refreshedAt := 0.
	origin := SystemClock continuousMicros.
	collected := Dictionary new.
	homeFacts := Dictionary new
]

{ #category : #channels }
TesseraNodeCaller >> asking: aClient do: aBlock [
	"aBlock's answer over aClient; nil when its channel breaks or the node refuses. The channel is closed then: an answer that came late would be taken for the next one's."
	aClient home: home.
	^ [ aBlock value: aClient ]
		on: NetError, TesseraFrameError
		do: [ :e |
			aClient close.
			e return: nil ]
]

{ #category : #sessions }
TesseraNodeCaller >> askAuthority: aBlock as: aCallerName [
	"aBlock's answer over a channel of its own to the identity authority in the role of aCallerName; nil when no channel opens, it breaks, or the authority refuses."
	| client |
	client := [ TesseraAuthorityClient to: authorityMachine port: authorityPort role: (self roleOf: aCallerName) over: connections ]
		on: TesseraTrustRefused
		do: [ :e | e return: nil ].
	client isNil ifTrue: [
		self refresh.
		^ nil ].
	^ [ [ aBlock value: client ] on: NetError, TesseraFrameError, TesseraAuthorityRefused do: [ :e | e return: nil ] ] ensure: [ client close ]
]

{ #category : #channels }
TesseraNodeCaller >> callers [
	"The names of the callers for which my machine is certified, in their roles' order."
	^ (connections trust credential roles select: [ :each | TesseraWireRoles isCaller: each ]) collect: [ :each | (each at: 2) utf8Decoded ]
]

{ #category : #channels }
TesseraNodeCaller >> clientTo: aNode as: aCallerName [
	"My channel to node aNode in the role of aCallerName, opened now where I hold none that is open, or where mine is behind (TesseraConnections isBehind:); nil when none opens, as where a floor passed my machine's credential, which is asked for anew then (refresh). My machine's credential is renewed on the way where that is due."
	| key held client |
	(keeper notNil and: [ keeper isDue ]) ifTrue: [ keeper refreshWithin: 5000 ].
	key := aNode printString , ' ' , aCallerName.
	held := clients at: key ifAbsent: [ nil ].
	(held notNil and: [ held isClosed not ]) ifTrue: [
		held isBehind ifFalse: [ ^ held ].
		held close ].
	client := [ TesseraNodeClient
			to: ((self deployment at: 10) at: aNode)
			port: (ports at: aNode)
			role: (self roleOf: aCallerName)
			peerRole: (TesseraTrustRecords replicaOfGroup: (self deployment at: 8))
			over: connections ]
		on: TesseraTrustRefused
		do: [ :e | e return: nil ].
	client isNil ifTrue: [ self refresh ] ifFalse: [ clients at: key put: client ].
	^ client
]

{ #category : #history }
TesseraNodeCaller >> configurationOf: anIndex root: aRootName classes: someNames [
	"The configuration of the deployment's anIndex-th home as its nodes built it (TesseraNodeMain configurationFromFacts:index:root:classes:trust:), for the history's header."
	^ TesseraNodeMain configurationFromFacts: self deployment index: anIndex root: aRootName classes: someNames trust: connections trust
]

{ #category : #accessing }
TesseraNodeCaller >> deployment [
	"The deployment's facts, asked of the identity authority the first time, until it answers, and judged as a node judges them (TesseraNodeMain facts:judgedBy:)."
	deployment isNil ifTrue: [
		deployment := TesseraNodeMain
			facts: (TesseraNodeMain askFactsAt: authorityPort machine: authorityMachine role: (self roleOf: self callers first) over: connections)
			judgedBy: connections trust ].
	^ deployment
]

{ #category : #delivering }
TesseraNodeCaller >> deliver: aBlock operation: aSelector request: aRequest to: aNode as: aCallerName [
	"aBlock's answer over my channel to node aNode in the role of aCallerName, naming my home where I was told one, recorded: the invocation once there is a channel (aSelector, #submit:, #lookUp: or #query:, with aRequest, an attempt or a query's bytes, and the home it goes to, homeId), then the reply when a response comes. nil when no channel opens, it breaks, or the node refuses the delivery."
	| client id response |
	client := self clientTo: aNode as: aCallerName.
	client isNil ifTrue: [ ^ nil ].
	deliveries := deliveries + 1.
	id := deliveries.
	history add: { self now. #invoke. id. aNode. aSelector. aRequest. self homeId } asReadOnlyCopy.
	response := self asking: client do: aBlock.
	response class == TesseraResponse ifTrue: [ history add: { self now. #reply. id. response } asReadOnlyCopy ].
	^ response
]

{ #category : #channels }
TesseraNodeCaller >> roleOf: aCallerName [
	^ TesseraTrustRecords caller: aCallerName utf8Encoded
]

{ #category : #sessions }
TesseraNodeCaller >> closeAtAuthority: aCallerName [
	"Close aCallerName's session at the identity authority's process (§1.5 L834: 'close at the authority to close everywhere'; its wire's record 3; TM6's slice 6k), in that caller's own role: the authority's certification that it is closed there, or nil where the authority could not be reached or refused. The homes learn of it by their own requests for certification, not from me; the history has no event for it, as it has none for a certification (the format's version 7)."
	^ self askAuthority: [ :client | client close: (self sessionNumberOf: aCallerName) as: aCallerName ] as: aCallerName
]

{ #category : #delivering }
TesseraNodeCaller >> deliveriesSince: aReading [
	"What I recorded from aReading of my clock (now) on, for a run's line about a request that took long: ', <ms after it> to node <n>' for a delivery, ', <ms after it> <the response>' for its answer. An attempt for which no channel opened is not among them."
	| line |
	line := WriteStream on: String new.
	(history select: [ :each | each first >= aReading ]) do: [ :each |
		line nextPutAll: ', '; nextPutAll: (each first - aReading) printString.
		(each at: 2) = #invoke
			ifTrue: [ line nextPutAll: ' to node '; nextPutAll: (each at: 4) printString ]
			ifFalse: [ line space; nextPutAll: (self class outcomeOf: (each at: 4)) ] ].
	^ line contents
]

{ #category : #'the authority''s outages' }
TesseraNodeCaller class >> commitsWithPorts: someClientPorts authorityPort: aPort [
	"TM4's slice 4f4, the caller's side of the identity authority's outages across processes (§7.2 L2398–L2402): once a node tells the root and alice's session is issued, a new request every 100 ms — replenish the stock by one under a token of its own, its answer awaited for 2 s at most — each written as 'commit <ms>' or 'unanswered <ms>', <ms> my clock. A caller of its own in another Task asks for sessions meanwhile (askForSessionsWithPorts:authorityPort:): one that waits for an authority that is away would commit nothing, whatever the nodes do. Runs until its process ends."
	| caller var count main places |
	main := self.
	places := someClientPorts asArray asReadOnlyCopy.
	caller := self ports: places authorityPort: aPort.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	[ caller sessionFor: 'alice' ] whileFalse: [ SystemClock sleepMillis: 200 ].
	self writeLine: 'caller ready'.
	Task execute: [ main askForSessionsWithPorts: places authorityPort: aPort ].
	count := 0.
	[ true ] whileTrue: [ | answer |
		count := count + 1.
		answer := caller submit: #replenish: with: #(1) token: 'outage-' , count printString as: 'alice' within: 2000.
		self writeLine: ((answer notNil and: [ (answer at: 2) isCommitted ]) ifTrue: [ 'commit ' ] ifFalse: [ 'unanswered ' ]) , caller now printString.
		SystemClock sleepMillis: 100 ]
]

{ #category : #'the authority''s outages' }
TesseraNodeCaller class >> askForSessionsWithPorts: someClientPorts authorityPort: aPort [
	"Ask the authority for a new session for bob every 2 s, or as soon as it is told that there is none where that takes longer, each written 'session <ms> <id>' or 'no session <ms>', until the process ends (commitsWithPorts:authorityPort:)."
	| caller |
	caller := self ports: someClientPorts authorityPort: aPort.
	[ true ] whileTrue: [ | began |
		began := caller now.
		self writeLine: ((caller sessionFor: 'bob')
			ifTrue: [ 'session ' , caller now printString , ' ' , (caller sessionNumberOf: 'bob') printString ]
			ifFalse: [ 'no session ' , caller now printString ]).
		SystemClock sleepMillis: (began + 2000 - caller now max: 0) ]
]

{ #category : #'the authority''s outages' }
TesseraNodeCaller class >> writeLine: aString [
	"aString and the line's end at once, so that no line of another Task comes between."
	Transcript show: aString , String lf
]

{ #category : #history }
TesseraNodeCaller >> noteCallsOfJournal: aMachineName at: aPort [
	"The calls that the non-production journal's process, on the machine aMachineName and the port aPort, recorded, as the history's journal and recipient events (the format's version 9; TM6's slice 6k2), each at the time the journal handled it on my time line (now: the continuous clock); whether its notes were read. A call that found the journal's process down reached no journal and is no event, as a delivery that finds no node is none."
	| client notes |
	client := TesseraJournalClient to: aMachineName utf8Encoded port: aPort role: (self roleOf: self callers first) over: connections within: 10000.
	client isNil ifTrue: [ ^ false ].
	notes := [ [ client notes ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ].
	notes isNil ifTrue: [ ^ false ].
	notes do: [ :each |
		faults add: { (each first - origin) // 1000 max: 0. #dispatch. each at: 2. each at: 3. each at: 4. each at: 5. each at: 6 } asReadOnlyCopy ].
	^ true
]

{ #category : #channels }
TesseraNodeCaller >> closeChannelsTo: aNode [
	self callers do: [ :each | | held |
		held := clients removeKey: aNode printString , ' ' , each ifAbsent: [ nil ].
		held isNil ifFalse: [ held close ] ]
]

{ #category : #sessions }
TesseraNodeCaller >> attestSessionOf: aCallerName [
	"A home did not accept the evidence of aCallerName's session, whose signer its machine does not know or its floor refuses by now: have the authority state it anew (§6.5.5, 'Re-attestation'), so that the next attempt under the same key carries that; whether it did."
	| stated |
	stated := self askAuthority: [ :client | client attest: (self sessionNumberOf: aCallerName) as: aCallerName ] as: aCallerName.
	stated isNil ifTrue: [ ^ false ].
	sessions at: aCallerName put: stated.
	attestations := attestations + 1.
	^ true
]

{ #category : #sessions }
TesseraNodeCaller >> attestations [
	"How many times a session of mine was stated anew (attestSessionOf:)."
	^ attestations
]

{ #category : #sessions }
TesseraNodeCaller >> isUnattested: aResponseOrNil [
	"Whether the response says that the home did not accept the evidence of the session (§6.5.5; NotAdmitted(SessionUnverified))."
	^ aResponseOrNil notNil and: [ aResponseOrNil kind = #notAdmitted and: [ aResponseOrNil text = #SessionUnverified ] ]
]

{ #category : #sessions }
TesseraNodeCaller >> keeper: aKeeper [
	"What keeps my machine's credential, over my connections; without one it lapses."
	keeper := aKeeper
]

{ #category : #sessions }
TesseraNodeCaller >> refresh [
	"No channel of mine opened: a floor may have passed my machine's credential. Ask for one, at most once a second (TesseraCredentialKeeper refreshWithin:)."
	| now |
	keeper isNil ifTrue: [ ^ self ].
	now := SystemClock monotonicMillis.
	now - refreshedAt < 1000 ifTrue: [ ^ self ].
	keeper refreshWithin: 5000.
	refreshedAt := SystemClock monotonicMillis
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> floorCaseWithPorts: someClientPorts authorityPort: aPort signalPort: anotherPort root: aRootName classes: someNames [
	"TM7's slice 7g: a floor that rises under load, its history named tm7-floor (floorCase:withPorts:authorityPort:signalPort:root:classes:)."
	^ self floorCase: 'tm7-floor' withPorts: someClientPorts authorityPort: aPort signalPort: anotherPort root: aRootName classes: someNames
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> rotationCaseWithPorts: someClientPorts authorityPort: aPort signalPort: anotherPort root: aRootName classes: someNames [
	"TM7's slice 7h: machines change their key pairs under load (TESSERA §6.5.3, 'Key rotation'), the nodes' and then the authority's; its history named tm7-rotation (floorCase:withPorts:authorityPort:signalPort:root:classes:)."
	^ self floorCase: 'tm7-rotation' withPorts: someClientPorts authorityPort: aPort signalPort: anotherPort root: aRootName classes: someNames
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> floorCase: aName withPorts: someClientPorts authorityPort: aPort signalPort: anotherPort root: aRootName classes: someNames [
	"TM7's slice 7g, the caller's side of a floor that rises under load (TESSERA §6.5.3, 'The size of a floor statement' and 'Exclusion'; §6.4.3, 'A lease whose signer is refused'): alice adds one to the stock at every step, each under a key of its own, until the harness listens on anotherPort, which it does once its operator is through; every twentieth commit is a line, and so is one that took half a second or longer, with what was delivered for it (deliveriesSince:). bob's session is issued at the beginning and used for the first time at the end, when the floor refuses what signed it: the authority states it anew. Then the count is read, and the history written, under aName. Answers how many commits were made, the count, how often a session was stated anew, and the longest time that one commit took."
	| caller var made var longest late read entries |
	caller := self ports: someClientPorts authorityPort: aPort.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionsFor: #('alice' 'bob') within: 60000) ifFalse: [ ^ 'the authority issued no sessions' ].
	made := 0.
	longest := 0.
	[ made > 0 and: [ made \\ 10 = 0 and: [ caller waitUntilJournal: anotherPort is: true within: 0 ] ] ] whileFalse: [ | began answer from took |
		began := SystemClock monotonicMillis.
		from := caller now.
		answer := caller submit: #replenish: with: #(1) token: aName , '-' , made printString as: 'alice' within: 60000.
		(answer notNil and: [ answer last isCommitted ]) ifFalse: [ ^ 'the ' , (made + 1) printString , 'th commit was not made: ' , (self outcomeOfPair: answer) ].
		took := SystemClock monotonicMillis - began.
		longest := longest max: took.
		made := made + 1.
		took >= 500 ifTrue: [ Transcript show: 'floor: commit ' , made printString , ' took ' , took printString , ' ms' , (caller deliveriesSince: from); cr ].
		made \\ 20 = 0 ifTrue: [ Transcript show: 'floor: ' , made printString , ' commits, the longest ' , longest printString , ' ms'; cr ].
		SystemClock sleepMillis: 40 ].
	late := caller submit: #replenish: with: #(1) token: aName , '-late' as: 'bob' within: 60000.
	(late notNil and: [ late last isCommitted ]) ifFalse: [ ^ 'the late session''s commit was not made: ' , (self outcomeOfPair: late) ].
	read := caller query: #count within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the read' ].
	caller collectEntriesFrom: read first.
	entries := caller collectedEntries.
	entries isNil ifTrue: [ ^ 'this caller''s copy of the log has a gap: ' , caller collectedSummary ].
	caller writeHistory: aName configuration: (caller configurationOf: 1 root: aRootName classes: someNames) entries: entries.
	^ 'the floor rose: ' , (made + 1) printString , ' commits, read ' , (read at: 2) result printString , ', sessions stated anew ' , caller attestations printString , ', the longest commit ' , longest printString , ' ms'
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> crowdAt: aNode ports: someClientPorts authorityPort: aPort [
	"TM7's slice 7z, the callers of the case of the two pools (§6.5.4, 'Open channels'; §7.10, 'The pools are separate'): every caller for which this process's machine is certified opens a channel to node aNode, keeps it, and asks over it again and again; one that has none tries again. Until the process ends; each change of how many have a channel is a line, 'crowd <with a channel> of <callers> at <milliseconds> ms, <openings that failed so far> failed', and so is each second."
	| caller names origin var failed var said var saidAt |
	caller := self ports: someClientPorts authorityPort: aPort.
	names := caller callers.
	origin := SystemClock monotonicMillis.
	failed := 0.
	said := nil.
	saidAt := 0.
	[ true ] whileTrue: [ | var held now |
		held := 0.
		names do: [ :each | | client |
			client := caller clientTo: aNode as: each.
			(client notNil and: [ (caller asking: client do: [ :it | it hello ]) notNil ])
				ifTrue: [ held := held + 1 ]
				ifFalse: [ failed := failed + 1 ] ].
		now := SystemClock monotonicMillis - origin.
		(held = said and: [ now - saidAt < 1000 ]) ifFalse: [
			said := held.
			saidAt := now.
			Transcript show: 'crowd ' , held printString , ' of ' , names size printString , ' at ' , now printString , ' ms, ' , failed printString , ' failed'; cr ].
		SystemClock sleepMillis: 20 ]
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> throngAt: aNode ports: someClientPorts authorityPort: aPort times: aCount [
	"The callers of the case of a node's own files (§6.5.4, 'Open channels'): every caller for which this process's machine is certified opens aCount channels to node aNode, one after the other, and keeps those that open. The line 'throng <open> of <tried>' says how many that were, and then I stay."
	| var held kept |
	kept := OrderedCollection new.
	held := 0.
	aCount timesRepeat: [ | caller |
		caller := self ports: someClientPorts authorityPort: aPort.
		kept add: caller.
		caller callers do: [ :each | | client |
			client := caller clientTo: aNode as: each.
			(client notNil and: [ (caller asking: client do: [ :it | it hello ]) notNil ]) ifTrue: [ held := held + 1 ] ] ].
	Transcript show: 'throng ' , held printString , ' of ' , (aCount * kept first callers size) printString; cr.
	[ true ] whileTrue: [ SystemClock sleepMillis: 1000 ]
]

{ #category : #'gate cases' }
TesseraNodeCaller class >> deafAt: aNode ports: someClientPorts authorityPort: aPort [
	"TM7's slice 7o, the caller of the case of a peer that does not read (§6.5.4, L1983; §7.10): it opens a channel to node aNode, asks two thousand times for the group's whole log, and takes no answer. The line 'deaf after 2000 questions' says so; until the process ends."
	| caller client |
	caller := self ports: someClientPorts authorityPort: aPort.
	client := caller clientTo: aNode as: caller callers first.
	client isNil ifTrue: [ ^ 'no channel to node ' , aNode printString ].
	2000 timesRepeat: [ client send: (TesseraWire entriesFrom: 1) ].
	Transcript show: 'deaf after 2000 questions'; cr.
	[ true ] whileTrue: [ SystemClock sleepMillis: 1000 ]
]

{ #category : #'the relay' }
TesseraNodeCaller class >> relayCaseWithPorts: someClientPorts authorityPort: aPort signalPort: anotherPort root: aRootName classes: someNames [
	"TM7's slice 7l, the caller's side of the cases with a relay in the path (TESSERA §6.5.1, whose adversary controls the network and holds no key): alice adds one to the stock at every step, each under a key of its own and tried again under it until it is answered (§1.4), each commit a line that names its node; every fifth is followed by a strict read, which must know them all (§2.3). It goes on until the harness listens on anotherPort. Then every node gives its log, which must be the others' (differencesIn:), and the history is written. Answers how many commits were made, the count read, and how far the logs agree."
	| caller var made var read agreed entries |
	caller := self ports: someClientPorts authorityPort: aPort.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionsFor: #('alice') within: 60000) ifFalse: [ ^ 'the authority issued no session' ].
	made := 0.
	read := nil.
	[ made > 0 and: [ made \\ 5 = 0 and: [ caller waitUntilJournal: anotherPort is: true within: 0 ] ] ] whileFalse: [ | answer |
		answer := caller submit: #replenish: with: #(1) token: 'tm7-relay-' , made printString as: 'alice' within: 120000.
		(answer notNil and: [ answer last isCommitted ]) ifFalse: [ ^ 'the ' , (made + 1) printString , 'th commit was not made: ' , (self outcomeOfPair: answer) ].
		made := made + 1.
		Transcript show: 'commit ' , made printString , ' at node ' , answer first printString; cr.
		made \\ 5 = 0 ifTrue: [
			read := caller query: #count within: 120000.
			read isNil ifTrue: [ ^ 'no node answered the read' ].
			read last result = made ifFalse: [ ^ 'the read after ' , made printString , ' commits: ' , read last result printString ] ].
		made \\ 100 = 0 ifTrue: [ caller collectEntriesFrom: answer first ].
		SystemClock sleepMillis: 40 ].
	agreed := caller differencesIn: someClientPorts size within: 30000.
	agreed isString ifTrue: [ ^ agreed ].
	entries := caller collectedEntries.
	entries isNil ifTrue: [ ^ 'this caller''s copy of the log has a gap: ' , caller collectedSummary ].
	caller writeHistory: 'tm7-relay' configuration: (caller configurationOf: 1 root: aRootName classes: someNames) entries: entries.
	^ 'the relay: ' , made printString , ' commits, read ' , read last result printString , ', the logs agree to ' , agreed printString
]

{ #category : #'the relay' }
TesseraNodeCaller >> differencesIn: aCount within: someMillis [
	"The logs compared from the first entry on (differencesIn:after:within:)."
	^ self differencesIn: aCount after: 0 within: someMillis
]

{ #category : #'the relay' }
TesseraNodeCaller >> differencesIn: aCount after: anIndex within: someMillis [
	"The last index to which every one of nodes 1 to aCount gives the same log after anIndex, which no node's compacted prefix reaches, once each has all that the first gave; or a String that says which entry of which node differs, or which node did not give its log within someMillis."
	| deadline var last |
	deadline := SystemClock monotonicMillis + someMillis.
	last := anIndex.
	1 to: aCount do: [ :node | | var entries |
		entries := nil.
		[ entries notNil and: [ entries notEmpty and: [ entries last index >= last ] ] ] whileFalse: [
			SystemClock monotonicMillis > deadline ifTrue: [ ^ 'node ' , node printString , ' did not give its log' ].
			entries isNil ifFalse: [ SystemClock sleepMillis: 100 ].
			entries := self entriesFrom: node after: anIndex ].
		entries do: [ :each | | kept |
			kept := collected at: each index ifAbsentPut: [ each ].
			kept checksum = each checksum ifFalse: [ ^ 'entry ' , each index printString , ' of node ' , node printString , ' differs' ] ].
		node = 1 ifTrue: [ last := entries last index ] ].
	^ last
]

{ #category : #'the relay' }
TesseraNodeCaller >> takeEntriesFrom: aQueue [
	"Keep the entries that a Task of its own has fetched meanwhile (keepLogWithPorts:authorityPort:into:until:); answers how many are kept, which is the index of the last."
	[ aQueue isEmpty ] whileFalse: [ | each |
		each := aQueue next.
		collected at: each index put: each ].
	^ collected size
]

{ #category : #'the relay' }
TesseraNodeCaller >> agreedIn: aCount from: aQueue within: someMillis [
	"The logs of nodes 1 to aCount compared from the last entry kept (differencesIn:after:within:). A compaction may drop that entry just then, and no node gives it any more: so it is tried for a sixth of the time, and again from the entry that is the last then."
	| var agreed var tries |
	tries := 0.
	agreed := nil.
	[ tries := tries + 1.
	agreed := self differencesIn: aCount after: (self takeEntriesFrom: aQueue) - 1 within: someMillis // 6.
	tries < 6 and: [ agreed isString and: [ agreed endsWith: 'did not give its log' ] ] ] whileTrue.
	^ agreed
]

{ #category : #accessing }
TesseraNodeCaller >> countOfNodes [
	^ ports size
]

{ #category : #'the relay' }
TesseraNodeCaller >> nodesHolding: anIndex [
	"The nodes, by id, that give the committed entry at anIndex now."
	^ ((1 to: ports size) select: [ :node | | entries |
		entries := self entriesFrom: node after: anIndex - 1.
		entries notNil and: [ entries notEmpty ] ]) asArray
]

{ #category : #'the relay' }
TesseraNodeCaller class >> keepingLogWithPorts: someClientPorts authorityPort: aPort during: aBlock [
	"aBlock's answer, given a queue into which a Task of its own puts every committed entry meanwhile (keepLogWithPorts:authorityPort:into:until:). For a run under scaled intervals, begun before its first request: the group drops its log from half the inclusion lag bound after the first completion on, and on a slow machine a few requests take longer than that. Whoever begins to fetch then never gets the first entries."
	| main places log over |
	main := self.
	places := someClientPorts asArray asReadOnlyCopy.
	log := SharedQueue new: 100000.
	over := SharedQueue new: 1.
	[ :itsLog :itsEnd | Task execute: [ main keepLogWithPorts: places authorityPort: aPort into: itsLog until: itsEnd ] ] value: log reference value: over reference.
	^ [ aBlock value: log ] ensure: [ over nextPut: true ]
]

{ #category : #'the relay' }
TesseraNodeCaller class >> keepLogWithPorts: someClientPorts authorityPort: aPort into: aQueue until: aCell [
	"Fetch the group's committed entries as they come and put each into aQueue, in the order of their indexes from the first and none left out, until something is in aCell (slowPathCaseWithPorts:…). Asked every 50 ms: from the cut of a checkpoint to the compaction that drops what lies before it, its copies are stored, told with a heartbeat and included by an entry, which takes some of these rounds. The node that answered last is asked, the next one where it gives nothing."
	| caller log over var next var node |
	caller := self ports: someClientPorts authorityPort: aPort.
	log := SharedQueue on: aQueue.
	over := SharedQueue on: aCell.
	next := 1.
	node := 1.
	[ over isEmpty ] whileTrue: [ | entries |
		entries := caller entriesFrom: node after: next - 1.
		entries
			ifNil: [ node := node \\ someClientPorts size + 1 ]
			ifNotNil: [ entries do: [ :each |
				each index = next ifTrue: [
					log nextPut: each.
					next := next + 1 ] ] ].
		SystemClock sleepMillis: 50 ]
]

{ #category : #'the relay' }
TesseraNodeCaller class >> slowPathCaseWithPorts: someClientPorts authorityPort: aPort signalPort: anotherPort root: aRootName classes: someNames scaled: someIntervals [
	"TM7's slice 7l, the caller's side of a path so slow that a checkpoint passes it in more time than an election waits (TESSERA §2.1, §5.1): alice commits as in relayCaseWithPorts:…, under a gate run's scaled intervals (TesseraNodeMain scale:by:), so that the group cuts a checkpoint and drops the log that a node which is away still lacks. Twelve sales with long names of orders go first: nothing dispatches them, so that each checkpoint holds some 45 KB, and it pauses 200 ms after each commit, since every commit makes the next checkpoint larger and a fast machine's would not pass the path in time. The history needs the log whole from its first entry, and a compaction drops what the caller has not fetched: a Task of its own does nothing but fetch it, whatever a commit waits for (keepLogWithPorts:authorityPort:into:until:). After every fifth commit a line says which nodes hold the log as of the fifth before it: 'commits <n>, held by 1 2 3'. It goes on until the harness listens on anotherPort; then the nodes' last entries are compared (agreedIn:from:within:) and the history is written, in the format's version 10. Answers as relayCaseWithPorts:… does, or that the log kept has a gap, once nothing more of it came for fifteen commits."
	| caller places |
	places := someClientPorts asArray asReadOnlyCopy.
	caller := self ports: places authorityPort: aPort.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionsFor: #('alice') within: 60000) ifFalse: [ ^ 'the authority issued no session' ].
	^ self keepingLogWithPorts: places authorityPort: aPort during: [ :log |
		(caller submit: #replenish: with: #(12) token: 'tm7-slow-stock' as: 'alice' within: 60000) isNil ifTrue: [ ^ 'no node committed the stock' ].
		1 to: 12 do: [ :each | | order sale |
			order := (String new: 1200 withAll: $a) , each printString.
			sale := caller submit: #sellOneFor: with: { order } asReadOnlyCopy token: 'tm7-slow-sale-' , each printString as: 'alice' within: 60000.
			(sale notNil and: [ sale last isCommitted ]) ifFalse: [ ^ 'the sale ' , each printString , ' did not commit: ' , (self outcomeOfPair: sale) ] ].
		self commitsOf: caller log: log until: anotherPort root: aRootName classes: someNames scaled: someIntervals ]
]

{ #category : #'the relay' }
TesseraNodeCaller class >> commitsOf: caller log: aQueue until: aPort root: aRootName classes: someNames scaled: someIntervals [
	"The commits of slowPathCaseWithPorts:…, whose caller has sold already and whose log comes into aQueue, until the harness listens on aPort, and what is judged after them: the String that this case answers."
	| var made var read var mark var still agreed entries |
	made := 0.
	read := nil.
	mark := 1.
	still := 0.
	[ made > 0 and: [ made \\ 5 = 0 and: [ caller waitUntilJournal: aPort is: true within: 0 ] ] ] whileFalse: [ | answer |
		answer := caller submit: #replenish: with: #(1) token: 'tm7-slow-' , made printString as: 'alice' within: 120000.
		(answer notNil and: [ answer last isCommitted ]) ifFalse: [ ^ 'the ' , (made + 1) printString , 'th commit was not made: ' , (self outcomeOfPair: answer) ].
		made := made + 1.
		Transcript show: 'commit ' , made printString , ' at node ' , answer first printString; cr.
		caller takeEntriesFrom: aQueue.
		made \\ 5 = 0 ifTrue: [ | holding |
			read := caller query: #count within: 120000.
			read isNil ifTrue: [ ^ 'no node answered the read' ].
			read last result = made ifFalse: [ ^ 'the read after ' , made printString , ' commits: ' , read last result printString ].
			holding := caller nodesHolding: mark.
			(caller takeEntriesFrom: aQueue) = mark ifTrue: [ still := still + 1 ] ifFalse: [ still := 0 ].
			still = 3 ifTrue: [ ^ 'this caller''s copy of the log does not grow: ' , caller collectedSummary ].
			mark := caller takeEntriesFrom: aQueue.
			Transcript show: (holding inject: 'commits ' , made printString , ', held by' into: [ :line :each | line , ' ' , each printString ]); cr ].
		SystemClock sleepMillis: 200 ].
	agreed := caller agreedIn: caller countOfNodes from: aQueue within: 30000.
	agreed isString ifTrue: [ ^ agreed ].
	entries := caller collectedEntries.
	entries isNil ifTrue: [ ^ 'this caller''s copy of the log has a gap: ' , caller collectedSummary ].
	caller noteReservationsIn: entries.
	caller
		writeHistory: 'tm7-slow'
		configuration: (TesseraNodeMain scale: (caller configurationOf: 1 root: aRootName classes: someNames) by: someIntervals)
		entries: entries
		version: 10.
	^ 'the relay: ' , made printString , ' commits, read ' , read last result printString , ', the logs agree to ' , agreed printString
]
