"The cases of TESSERA §7.2 that need one home to fail while another goes on, in one group, as v1.6's L2112 makes them: under the default profile the second home is in the group of the first, which commits for both or for neither, so the failure is made at the failing home's replicas, for that home alone — its suppliers send no reply (#silenceSupplier), or its observations of publication are held back while its suppliers answer (#holdObservations) — (TESSERA v1.6, slice 5o), on the ground of TesseraStagingCase: B, the case's home, fails, and each test opens A, a further home of the same group, that stages. L2266 (a queue full of attempts that wait) and L2269 (a session that closes during a wait) run here with B's observations held; TesseraSeveralGroupsTest runs them with B in a group that has lost its quorum. TesseraStagingTimeTest and TesseraProbeTest run L2232 and L2236 to L2241 with B's suppliers silent in the same group. deliver:operation:toHome: carries a strict read, a status lookup or a session's closure to a home of the group."
Class {
	#name : #TesseraFailingHomeTest,
	#superclass : #TesseraStagingCase,
	#category : 'Tessera-Simulation-Tests'
}

{ #category : #helpers }
TesseraFailingHomeTest >> deliver: aRequest operation: anOperation toHome: aHome [
	"Have aRequest delivered now as anOperation (#submit:, #query:, #lookUp:, #closeSession:) to the leader's replica of aHome, a home of the case's group, without running the world; answers the queue its response comes back on (responseOn:)."
	| replies |
	replies := SharedQueue new: 4.
	(world request: #invoke:operation:node:home:at:replyTo: withArguments: { aRequest. anOperation. self leader. aHome. self now. replies reference } asReadOnlyCopy) observation value.
	^ replies
]

{ #category : #helpers }
TesseraFailingHomeTest >> observationsOfBAnswered [
	"Whether any request for observations of publication has been answered (TesseraWorld observationLog, #answer): B's are held, and no other home is awaited here."
	^ (self ask: #observationLog) anySatisfy: [ :each | (each at: 2) = #answer ]
]

{ #category : #tests }
TesseraFailingHomeTest >> testAQueueFullOfAttemptsThatWaitGivesWay [
	"§7.2 L2266–L2267 in one group (L2112: the failure made at the failing home's replicas, for that home alone; TESSERA v1.6, slice 5o; §6.2, 'A full queue'): every observation of publication at B, the case's home, is held back for the rest of the case, as a B that cannot make an entry would, while B's suppliers answer fetches. At A, a further home of the same group whose attempt queue has five positions, five keys each declare a distinct OID of B under which nothing is published, and each gives up its place at its deadline to await publication. Then a request that declares nothing, a strict read of A's own state, a status lookup and a request that declares an object of A arrive at once: each is given a position and decided, none refused QueueFull. Each that finds the queue full ends the awaiting attempt with the latest position, NotAdmitted(QueueFull), recording nothing: the attempts ended are the latest ones, and the earliest keeps its position, still unanswered."
	| stager home small unused waiting plain read lookup declaring ended held |
	stager := self openStager: [ :each | (each withStagedBytes: TesseraProfile gateStagedBytes places: 5 deadline: self deadlineMicros) withQueueOf: 5 groupsOf: 4 ].
	home := stager first home.
	small := self standInOf: (self submit: #publishCatalogue:of: with: #(1 8) at: stager token: 'c1') result oid.
	unused := self unpublishedOfB: 5.
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	waiting := (1 to: 5) collect: [ :i |
		self at: stager send: #labelOf: with: { unused at: i } reading: { unused at: i } testing: #() token: 'w' , i printString attempt: 1 ].
	self runFor: 1500.
	self assert: 5 equals: ((self at: stager ask: #placeHolds) count: [ :each | (each at: 6) = #awaitingPublication ]).
	self assert: (waiting allSatisfy: [ :each | (self responseOn: each) isNil ]) description: 'an awaiting attempt was answered before the queue filled'.
	plain := self at: stager send: #stock:count: with: { 'widget'. 1 } reading: #() testing: #() token: 'n1' attempt: 1.
	read := self deliver: (TesseraTce encode: (TesseraRecords queryReceiver: (TesseraQualifiedReference timeline: 1 oid: stager last oid) operation: (TesseraRecords sendOperation: #countOf:) arguments: #('widget') declared: #())) operation: #query: toHome: home.
	lookup := self deliver: (Tessera attemptOn: stager last reading: #() testing: #() requestId: (alice requestId: 'l1') send: #stock:count: withArguments: { 'widget'. 1 } attempt: 1) operation: #lookUp: toHome: home.
	declaring := self at: stager send: #sumOfLabelsIn: with: { small } reading: { small } testing: #() token: 'd1' attempt: 1.
	self runFor: 2000.
	{ plain. read. lookup. declaring } with: #('declaring nothing' 'the strict read' 'the lookup' 'declaring A''s object') do: [ :each :name | | response |
		response := self responseOn: each.
		self assert: response notNil description: name , ' was not decided'.
		self deny: (response kind = #notAdmitted or: [ response kind = #unavailable ]) description: name , ' was refused: ' , response printString ].
	ended := (waiting collect: [ :each | self responseOn: each ]) asArray.
	held := ended indexOf: (ended detect: [ :each | each notNil ] ifNone: [ nil ]).
	self assert: held > 1 description: 'no awaiting attempt gave way, or the earliest did'.
	(ended copyFrom: held to: 5) do: [ :each |
		self assert: (each notNil and: [ each kind = #notAdmitted ]) description: 'an attempt later than one that gave way did not: ' , each printString.
		self assert: each text equals: #QueueFull ].
	(ended copyFrom: 1 to: held - 1) do: [ :each | self assert: each isNil description: 'an earlier awaiting attempt lost its position: ' , each printString ].
	self deny: self observationsOfBAnswered description: 'an observation of B was answered'
]

{ #category : #tests }
TesseraFailingHomeTest >> testASessionThatClosesDuringAWaitEndsTheAttempt [
	"§7.2 L2269–L2270 in one group (L2112; TESSERA v1.6, slice 5o; §6.2, 'When a session closes'): every observation of publication at B, the case's home, is held back for the rest of the case while B's suppliers answer fetches. A key K of Bob's session at A, a further home of the same group, declares an OID of B under which nothing is published, so K awaits publication, gives up its place at its deadline and waits at its position. A retry of K joins it. Bob's session is closed at A, on the identity authority's certification, and Bob keeps retrying K, sending no status lookup. K never runs: once the closure is applied, the waiting attempt and the retry joined to it are answered ClosedSession by an observation at A while B's observations are still held, and a retry after the closure joins no attempt in progress — it is answered ClosedSession as well."
	| stager unused key first joined certification closed late |
	stager := self openStager: [ :each | each withStagedBytes: TesseraProfile gateStagedBytes places: 4 deadline: self deadlineMicros ].
	unused := (self unpublishedOfB: 1) first.
	key := [ :attempt | Tessera attemptOn: stager last reading: { unused } testing: #() requestId: (bob requestId: 'k1') send: #labelOf: withArguments: { unused } attempt: attempt ].
	self fault: { #holdObservations. configuration home } asReadOnlyCopy.
	first := self deliver: (key value: 1) toHome: stager first home.
	self runFor: 1500.
	self assert: ((self at: stager ask: #placeHolds) anySatisfy: [ :each | (each at: 6) = #awaitingPublication ]) description: 'K did not come to await publication'.
	joined := self deliver: (key value: 2) toHome: stager first home.
	self runFor: 100.
	self assert: (self responseOn: first) isNil description: 'K was answered before the closure'.
	certification := (authority request: #closeSession:requestedBy: with: bob session with: bob caller) observation value.
	closed := self deliver: (TesseraSessionClose session: bob session requester: nil statement: certification) operation: #closeSession: toHome: stager first home.
	self runFor: 1000.
	self assert: (self responseOn: closed) kind equals: #closed.
	self assert: (self responseOn: first) kind equals: #closedSession.
	self assert: (self responseOn: joined) kind equals: #closedSession.
	late := self deliver: (key value: 3) toHome: stager first home.
	self runFor: 1000.
	self assert: (self responseOn: late) kind equals: #closedSession.
	self deny: self observationsOfBAnswered description: 'an observation of B was answered during the wait'
]
