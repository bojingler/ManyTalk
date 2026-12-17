"I am a caller of a group of TESSERA nodes, in a process of its own granted their client ports (ports, by node id), and I keep what I send and receive as the checker's history (the branch's decision T27; tessera/docs/history-format.md). Every delivery goes over a connection of its own (deliver:operation:request:to:): once a connection is made it is recorded as an invocation at that node, and the answer, when one comes, as its reply; a delivery that finds no node listening is not recorded, since nothing reached the group. factsWithin: and sessionFor: ask for the home's facts and a caller's session (not recorded; sessions holds one statement per caller's name). submit:with:token:as:within: delivers a keyed request to the nodes in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome; query:within: a strict query of the root until a node reads it; leader is the node that answered last with authority. submitWithoutReply:with:token:as: sends a request there and closes its connection without reading the answer: §8's lost reply, recorded as an invocation and a dropped reply. waitUntilGone:within: and waitUntilBack:within: note, for the reader, the end and the return of a node they see. writeHistory:configuration:entries: writes the history on the Transcript between a line '>>> tessera-history <name>' and a line '<<< tessera-history': the header from the deployment's configuration (every node builds the same, TesseraNodeMain), my events in the order I saw them, then the committed entries a node gave (entriesFrom:). A run whose nodes compact their logs collects the committed entries while it runs (collectEntriesFrom:, collected, merged by index), so that the history holds the whole log although a node's log begins after its base (TM4's slice 4g). decisiveCaseWithPorts:deployment:root:classes: is TM3's gate, the caller's side; retirementCaseWithPorts:deployment:root:classes:scaled: is TM4's: a key that completes, retires and is answered retiredRequest across processes.

Several homes (TM5's slice 5i3, T52): atHome: names the home my deliveries go to from then on (TesseraNodeClient home:; home, nil for a node's first home), and my facts are then that home's, kept by home once factsWithin: has told them (homeFacts). Every invocation I record names its home, so that the run's history can be written in the format's version 3 (writeHistory:configurations:entries:). A request may declare objects of other homes for reading (submit:with:reading:token:as:within:, submitWithoutReply:with:reading:token:as:), its binding then carrying them (§1.2 rule 2); query:with:within: reads with arguments. stagingCaseWithPorts:authorityPort:deployment:homes: is TM5's staging across processes, the caller's side."
Class {
	#name : #TesseraNodeCaller,
	#superclass : #IdentityObject,
	#instVars : [ 'ports', 'facts', 'sessions', 'leader', 'history', 'faults', 'deliveries', 'attempts', 'origin', 'collected', 'home', 'homeFacts' ],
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
	"aBlock's answer over a connection of its own to node aNode, naming my home where I was told one (atHome:), not recorded; nil when no connection is made, it breaks, or the node refuses the delivery."
	| client |
	client := TesseraNodeClient connectToPort: (ports at: aNode).
	client isNil ifTrue: [ ^ nil ].
	client home: home.
	^ [ [ aBlock value: client ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ]
]

{ #category : #delivering }
TesseraNodeCaller >> deliver: aBlock operation: aSelector request: aRequest to: aNode [
	"aBlock's answer over a connection of its own to node aNode, naming my home where I was told one, recorded: the invocation once the connection is made (aSelector, #submit:, #lookUp: or #query:, with aRequest, an attempt or a query's bytes, and the home it goes to, homeId), then the reply when a response comes. nil when no connection is made, it breaks, or the node refuses the delivery."
	| client id response |
	client := TesseraNodeClient connectToPort: (ports at: aNode).
	client isNil ifTrue: [ ^ nil ].
	client home: home.
	deliveries := deliveries + 1.
	id := deliveries.
	history add: { self now. #invoke. id. aNode. aSelector. aRequest. self homeId } asReadOnlyCopy.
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
	(aResponse notNil and: [ aResponse kind = #redirect and: [ aResponse text isInteger and: [ aResponse text between: 1 and: ports size ] ] ]) ifTrue: [ ^ aResponse text ].
	^ aNode \\ ports size + 1
]

{ #category : #accessing }
TesseraNodeCaller >> now [
	"Milliseconds since I was made, the events' time, for the reader: on the continuous clock, which the non-production journal's process notes its calls by (noteJournalCallsAt:), so that the processes of one machine share one time line (hood item H13; TM6's slice 6k2)."
	^ (SystemClock continuousMicros - origin) // 1000
]

{ #category : #delivering }
TesseraNodeCaller >> query: aSelector within: someMillis [
	"A strict query of the root without arguments (query:with:within:)."
	^ self query: aSelector with: #() within: someMillis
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
	origin := SystemClock continuousMicros.
	collected := Dictionary new.
	homeFacts := Dictionary new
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
	"Write the run's history in the format's version 5 (slice 5q; version 2 until then; writeHistory:configuration:entries:version:)."
	^ self writeHistory: aName configuration: aConfiguration entries: someEntries version: 5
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

{ #category : #'the authority''s outages' }
TesseraNodeCaller class >> commitsWithPorts: someClientPorts deployment: aName root: aRootName classes: someNames [
	"TM4's slice 4f4, the caller's side of the identity authority's outages across processes (§7.2 L2374–L2378): once a node tells the root and alice's session is issued, a new request every 100 ms — replenish the stock by one under a token of its own, its answer awaited for 2 s at most — each written as 'commit <ms>' or 'unanswered <ms>', <ms> my clock; every 2 s a new session for bob, written 'session <ms> <id>' or 'no session <ms>'. Runs until its process ends."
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

{ #category : #'the retirement' }
TesseraNodeCaller class >> retirementCaseWithPorts: someClientPorts deployment: aName root: aRootName classes: someNames scaled: someIntervals [
	"TM4's slice 4g, the caller's side of a retirement across processes (§1.5 'Retirement', §1.4 rule 2), the nodes running a gate run's scaled intervals { tickMicros. retireMicros. inclusionLagMicros }: replenish the stock by two under one key ('committed at node N'); then retry the key every 2 s, which is answered by its recorded completion until it retires and then retiredRequest, without running, for at most four times T_retire, and between the retries keep the committed log every node gives (collectEntriesFrom:) every 100 ms, so that the prefix a qualifying checkpoint lets the nodes drop is fetched before they drop it (fetched every 2 s it was lost once, in the full check of 2026-12-04 04:30, the machine loaded); retry it once more; read the count; write the run as the checker's history in the format's version 5 (slice 5q; version 2 until then), from the log kept, which must run unbroken from the first entry to the read's (a gap otherwise); answer the line 'retirement: …', with how long after the commit the caller first saw an inclusion record cover it, to 100 ms. A key that does not retire is answered with what the log kept holds, for the reader."
	| caller first committedAt deadline var retired var includedAt var last again read configuration entries |
	caller := self ports: someClientPorts.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionFor: 'alice') ifFalse: [ ^ 'no node issued the session' ].
	first := caller submit: #replenish: with: #(2) token: 'tm4-retire' as: 'alice' within: 60000.
	first isNil ifTrue: [ ^ 'no node committed the request' ].
	(first at: 2) isCommitted ifFalse: [ ^ 'unexpected: ' , (first at: 2) kind ].
	committedAt := caller now.
	Transcript show: 'committed at node ' , first first printString; cr.
	deadline := SystemClock monotonicMillis + ((someIntervals at: 2) // 1000 * 4).
	retired := nil.
	includedAt := nil.
	last := nil.
	[ retired isNil and: [ SystemClock monotonicMillis < deadline ] ] whileTrue: [ | response |
		20 timesRepeat: [
			SystemClock sleepMillis: 100.
			1 to: someClientPorts size do: [ :node | caller collectEntriesFrom: node ].
			(includedAt isNil and: [ caller includesInclusionOf: 'tm4-retire' ]) ifTrue: [ includedAt := caller now ] ].
		response := caller submit: #replenish: with: #(2) token: 'tm4-retire' as: 'alice' within: 10000.
		response isNil ifFalse: [ last := (response at: 2) kind ].
		(response notNil and: [ (response at: 2) kind = #retiredRequest ]) ifTrue: [ retired := response ] ].
	retired isNil ifTrue: [
		^ 'the key did not retire within four times T_retire: inclusion seen ' , (includedAt isNil ifTrue: [ 'never' ] ifFalse: [ (includedAt - committedAt) printString , ' ms after the commit' ])
			, '; the last answer ' , last printString , '; the log kept: ' , caller collectedSummary ].
	again := caller submit: #replenish: with: #(5) token: 'tm4-retire' as: 'alice' within: 30000.
	again isNil ifTrue: [ ^ 'no node answered the retry under another binding' ].
	read := caller query: #count within: 30000.
	read isNil ifTrue: [ ^ 'no node answered the read' ].
	1 to: someClientPorts size do: [ :node | caller collectEntriesFrom: node ].
	entries := caller collectedEntries.
	(entries isNil or: [ entries size < (read at: 2) revision ]) ifTrue: [
		^ 'the log kept has a gap: a compaction dropped entries before they were fetched; the log kept: ' , caller collectedSummary , ', the read at revision ' , (read at: 2) revision printString ].
	configuration := (((TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: aName utf8Encoded) deployment: aName utf8Encoded root: aRootName classes: someNames)
		withTicksOf: someIntervals first rateBound: TesseraProfile timerRateBound)
		withRetirementAfter: (someIntervals at: 2) inclusionLag: (someIntervals at: 3)).
	caller writeHistory: 'tm4-retirement' configuration: configuration entries: entries version: 5.
	^ 'retirement: retried at node ' , retired first printString , ': ' , (retired at: 2) kind , ' ' , (retired at: 2) disposition printString
		, '; under another binding: ' , (again at: 2) kind , ' ' , (again at: 2) disposition printString
		, '; read ' , (read at: 2) result printString
		, '; inclusion seen ' , (includedAt isNil ifTrue: [ 'never' ] ifFalse: [ (includedAt - committedAt) printString , ' ms' ]) , ' after the commit'
		, '; T_retire ' , ((someIntervals at: 2) // 1000000) printString , ' s, inclusion lag bound ' , ((someIntervals at: 3) // 1000) printString , ' ms'
]

{ #category : #history }
TesseraNodeCaller >> includesInclusionOf: aToken [
	"Whether the entries kept so far hold the completion of the key whose token is aToken and an inclusion record (INC, 73) whose cut covers it."
	| completion |
	completion := collected values detect: [ :each |
		each type = #mutationCompletion and: [ ((TesseraTce decode: each payload) at: 2) last = aToken utf8Encoded ] ] ifNone: [ nil ].
	completion isNil ifTrue: [ ^ false ].
	^ collected values anySatisfy: [ :each |
		each type = #checkpointControl and: [ | record |
			record := TesseraTce decode: each payload.
			record first = 73 and: [ (record at: 3) >= completion index ] ] ]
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
TesseraNodeCaller class >> stagingCaseWithPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName homes: someHomes [
	"TM5's slice 5i3, the caller's side of staging across processes (§1.2 rules 2 to 5; T52): a group of two homes on three nodes, someHomes { rootName. classNames } each as the nodes run them (TesseraNodeMain runNode:…homes:scaled:), two shops (shop-1). At the first home alice publishes an item deeply immutable (§1.1.3); at the second, three requests that stock widgets each declare for reading an object of another home, which the leader stages before it admits them: the published item, fetched from its node's own replica of the first home; an OID of the first home's reservation under which nothing is published, observed there; an OID of a home the authority never issued, looked up at the authority's process. None sends to what it declares, so each commits (§1.1.1, 'A reference under which nothing is published'). Then bob's request declaring the item is sent to the leader and its reply lost, and the harness kills the leader on my line 'sent at node <n>', wherever its staging or its commit stands (§8); the retry commits once. The run's history goes out in the format's version 3, the header's homes built from the deployment's facts the authority's process answers."
	| caller facts configurations first second published item unpublished unheld staged observed lookedUp x gadget gadgets widgets entries |
	caller := self ports: someClientPorts.
	facts := TesseraNodeMain askFactsAt: anAuthorityPort.
	configurations := ((1 to: someHomes size) collect: [ :index | TesseraNodeMain configurationFromFacts: facts index: index root: (someHomes at: index) first classes: ((someHomes at: index) at: 2) ]) asArray.
	first := configurations first home.
	second := (configurations at: 2) home.
	configurations do: [ :each |
		caller atHome: each home.
		(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root of home ' , each home printString ] ].
	(#('alice' 'bob') allSatisfy: [ :each | caller sessionFor: each ]) ifFalse: [ ^ 'no node issued the sessions' ].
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
	"A strict query of the root with someArguments delivered to the nodes in turn, following redirects, until one reads it (§2.3): { node. response }; nil when none does in someMillis."
	| bytes var node deadline |
	bytes := TesseraNodeClient queryFor: facts send: aSelector with: someArguments.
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
TesseraNodeCaller >> submit: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName within: someMillis [
	"Deliver a keyed request of the send form to the root, its binding declaring someReferences for reading, under aCallerName's session and aToken, to the nodes in turn, following redirects, each delivery a fresh attempt under the same key (§1.4), until one answers with a recorded outcome — committed, rejected, a request ID conflict, a retired request (TM4's slice 4c) —: { node. response }; nil when none does in someMillis."
	| var node deadline |
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | attempt response |
		attempt := self attemptFor: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName.
		response := self deliver: [ :client | client submit: attempt ] operation: #submit: request: attempt to: node.
		(response notNil and: [ #(#committed #rejected #requestIdConflict #retiredRequest) includes: response kind ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		node := self nodeAfter: node response: response.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #'the gate' }
TesseraNodeCaller >> submitWithoutReply: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName [
	"Send a keyed request, its binding declaring someReferences for reading, to the node that answered last with authority, naming my home where I was told one, and close its connection without reading the answer: §8's lost reply. The node runs the delivery all the same. Recorded as an invocation and a dropped reply; answers the node, or nil when no connection is made."
	| node attempt client id |
	node := leader ifNil: [ 1 ].
	attempt := self attemptFor: aSelector with: someArguments reading: someReferences token: aToken as: aCallerName.
	client := TesseraNodeClient connectToPort: (ports at: node).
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

{ #category : #sessions }
TesseraNodeCaller >> closeAtAuthority: aCallerName port: aPort [
	"Close aCallerName's session at the identity authority's process on aPort (§1.5 L822: 'close at the authority to close everywhere'; its wire's record 3; TM6's slice 6k): the authority's certification that it is closed there, or nil where the authority could not be reached or refused. The homes learn of it by their own requests for certification, not from me; the history has no event for it, as it has none for a certification (the format's version 7)."
	| client |
	client := TesseraAuthorityClient connectToPort: aPort within: 10000.
	client isNil ifTrue: [ ^ nil ].
	^ [ [ client close: (self sessionNumberOf: aCallerName) as: aCallerName ] on: Error do: [ :e | e return: nil ] ]
		ensure: [ client close ]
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
TesseraNodeCaller class >> retirementCaseWithPorts: someClientPorts authorityPort: anAuthorityPort deployment: aName root: aRootName classes: someNames scaled: someIntervals [
	"TM4's slice 4g's retirement across processes (retirementCaseWithPorts:deployment:root:classes:scaled:), and with it TM6's slice 6k's session closed at the identity authority and compacted across processes (§1.5 L822, L845 to L870; ending the profile's difference 21): bob, whose session holds one completion, closes it at the authority's process on anAuthorityPort; the home's leader learns of it from its own request for certification, at the interval someIntervals' fourth names, closes the certified range (closeRange) and, once T_retire has been credited since the range's inclusion and bob's completion is retired, compacts it to a retired range (compactRange). The caller waits for both, the retired key and the retired range, for four times T_retire at most, and writes the history in the format's version 10, its reservation events from the log (noteReservationsIn:)."
	| caller first bobs bobSession closed deadline var retired var ranged var last again read configuration entries |
	caller := self ports: someClientPorts.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionFor: 'alice') ifFalse: [ ^ 'no node issued the session' ].
	(caller sessionFor: 'bob') ifFalse: [ ^ 'no node issued bob''s session' ].
	first := caller submit: #replenish: with: #(2) token: 'tm4-retire' as: 'alice' within: 60000.
	first isNil ifTrue: [ ^ 'no node committed the request' ].
	(first at: 2) isCommitted ifFalse: [ ^ 'unexpected: ' , (first at: 2) kind ].
	bobs := caller submit: #replenish: with: #(1) token: 'tm6-bob' as: 'bob' within: 60000.
	(bobs notNil and: [ (bobs at: 2) isCommitted ]) ifFalse: [ ^ 'bob''s request did not commit' ].
	bobSession := caller sessionNumberOf: 'bob'.
	closed := caller closeAtAuthority: 'bob' port: anAuthorityPort.
	closed isNil ifTrue: [ ^ 'the authority did not close bob''s session' ].
	Transcript show: 'committed at node ' , first first printString , '; bob''s session ' , bobSession printString , ' closed at the authority'; cr.
	deadline := SystemClock monotonicMillis + ((someIntervals at: 2) // 1000 * 4).
	retired := nil.
	ranged := false.
	last := nil.
	[ (retired isNil or: [ ranged not ]) and: [ SystemClock monotonicMillis < deadline ] ] whileTrue: [
		20 timesRepeat: [
			SystemClock sleepMillis: 100.
			1 to: someClientPorts size do: [ :node | caller collectEntriesFrom: node ] ].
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
	1 to: someClientPorts size do: [ :node | caller collectEntriesFrom: node ].
	entries := caller collectedEntries.
	(entries isNil or: [ entries size < (read at: 2) revision ]) ifTrue: [
		^ 'the log kept has a gap: a compaction dropped entries before they were fetched; the log kept: ' , caller collectedSummary , ', the read at revision ' , (read at: 2) revision printString ].
	configuration := TesseraNodeMain scale: (TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: aName utf8Encoded) deployment: aName utf8Encoded root: aRootName classes: someNames) by: someIntervals.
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
	| var node deadline |
	node := 1.
	deadline := SystemClock monotonicMillis + someMillis.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [ | attempt response |
		attempt := self attemptFor: aSelector with: someArguments reading: #() token: aToken as: aCallerName.
		response := self deliver: [ :client | client submit: attempt ] operation: #submit: request: attempt to: node.
		(response notNil and: [ #(#committed #rejected #requestIdConflict #retiredRequest) includes: response kind ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		(response notNil and: [ response kind = #notAdmitted and: [ response text asString = 'OutboxBacklogExceeded' ] ]) ifTrue: [
			leader := node.
			^ { node. response } ].
		node := self nodeAfter: node response: response.
		SystemClock sleepMillis: 100 ].
	^ nil
]

{ #category : #history }
TesseraNodeCaller >> noteJournalCallsAt: aPort [
	"The calls the non-production journal's process on aPort recorded, as the history's journal and recipient events (the format's version 9; TM6's slice 6k2), each at the time the journal handled it on my time line (now: the continuous clock); whether its notes were read. A call that found the journal's process down reached no journal and is no event, as a delivery that finds no node is none."
	| client notes |
	client := TesseraJournalClient connectToPort: aPort within: 10000.
	client isNil ifTrue: [ ^ false ].
	notes := [ [ client notes ] on: NetError, TesseraFrameError do: [ :e | e return: nil ] ] ensure: [ client close ].
	notes isNil ifTrue: [ ^ false ].
	notes do: [ :each |
		faults add: { (each first - origin) // 1000 max: 0. #dispatch. each at: 2. each at: 3. each at: 4. each at: 5. each at: 6 } asReadOnlyCopy ].
	^ true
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
	  socket := [ NetSocket connectToPort: aPort timeoutMillis: 1000 ] on: NetError do: [ :e | e return: nil ].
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
TesseraNodeCaller class >> drainCaseWithPorts: someClientPorts journalPort: aJournalPort deployment: aName root: aRootName classes: someNames quota: aByteCount [
	"TM6's slice 6k2: §7.3's drain test across processes (L2478 to L2486), its item 4 with the journal's process killed and started again. The nodes dispatch the home's outbox to the non-production journal's process on aJournalPort under an outbox quota of aByteCount bytes for the home and its group (TesseraNodeMain dispatch:quota:). A sale's item is registered, dispatched, resolved, acknowledged and compacted; then the harness kills the journal's process (my line 'kill the journal'), and sales are admitted until one is refused NotAdmitted(OutboxBacklogExceeded), against no key (items 1 and 2), while a mutation without effects, a retry answered from its record and a strict read go on (item 3); the harness starts the journal again over its data directory (my line 'restart the journal'), which replays what it recorded; the items drain — registered, dispatched, resolved, compacted — and the refused key commits under its key (item 4). The history, in the format's version 10, holds the journal's calls as its process noted them (noteJournalCallsAt:) beside my events and the group's log."
	| caller stock sale var admitted var refused var count mutation retried var read again configuration entries |
	caller := self ports: someClientPorts.
	(caller factsWithin: 120000) ifFalse: [ ^ 'no node told the root' ].
	(caller sessionFor: 'alice') ifFalse: [ ^ 'no node issued the session' ].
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
	entries isNil ifTrue: [ ^ 'the log kept has a gap: ' , caller collectedSummary ].
	(caller noteJournalCallsAt: aJournalPort) ifFalse: [ ^ 'the journal''s notes could not be read' ].
	configuration := TesseraNodeMain
		dispatch: (TesseraNodeMain configurationFrom: (TesseraNodeMain newAuthority: aName utf8Encoded) deployment: aName utf8Encoded root: aRootName classes: someNames)
		quota: aByteCount.
	caller noteReservationsIn: entries.
	caller writeHistory: 'tm6-drain' configuration: configuration entries: entries version: 10 recipient: #idempotent.
	^ 'drain: ' , admitted printString , ' sales admitted, sale ' , refused printString , ' refused OutboxBacklogExceeded; a mutation without effects, a retry and a read went on; after the journal''s restart '
		, (admitted + 2) printString , ' items compacted; the refused key committed; read ' , (read at: 2) result printString
]
