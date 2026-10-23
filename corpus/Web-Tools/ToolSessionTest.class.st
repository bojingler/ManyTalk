"The tool protocol over a RecordingConnection: evaluation replies, error replies, unknown operations, malformed requests, the transcript fan-out of ADR-017 J (the session subscribes its own SharedQueue with the Transcript service; Transcript flush waits until the service handled what was written before), the read-only browsing operations code.packages, code.classes, code.class, code.protocols and code.source (happy path and notFound for each), lifecycle.self, the diagnostics diag.processes, diag.actors and diag.waitChains (a turn of ToolSessionActorFixture waiting on a future is a known edge), the region and lease inspector of ADR-018 K (lifecycle.regions over the regions the session's evaluations answered, kept up to a bound; diag.grants listing this process's live task scopes with their owner, bounded, beside the lease diagnostics and the structured ledger counts; diagnostic records read generically, unknown elements included), the shared regions of ADR-019 J.9 under it (a SharedRegion the session's task created, kept beside an OwnedRegion with its kind and described as its manager sees it — registrations, and the grant while a scope's child borrows a subregion —; one another process created, described only as any holder may know it; the bound shared by both kinds; nothing of a transaction held over a shared region's objects under lifecycle.regions; diag.grants listing a read-only lease over a shared region's range with its holder), the provisional-attempts view of ADR-019 N (diag.attempts listing an attempt held at a checkpoint inside its body with the eight fields of RuntimeDiagnostics attempts, diag.processes marking its process inTransaction, the bound with the oldest transaction first, nothing of it under lifecycle.*), the #access edges of ADR-019 I.4 as diag.waitChains answers them (a task waiting in awaitAt:put: under a child's read-only borrow, and a transaction waiting at its retry point, each a known edge to the borrower, the cycle the borrower closes by waiting for the waiter answered first), the closed-child families of ADR-020 N (diag.attempts answering a family as a tree — the owner's attempt with its family entry and its operation's transaction-local grant counted, a member waiting on turn with its candidate success right after it, one level deeper, marked in diag.processes —, the grant under diag.grants with its transaction's age and never under lifecycle.regions or lifecycle.self; the tree order and the family entries of synthetic records; a lease record's seventh element named transaction), and server.stop (#stop sent to the listener's reference, here the fixture's; unavailable without one). The evaluation tests are the first-light tests of M1: they need the compiler bridge. The children and tasks of the transaction and access tests report through SharedStorage cells and capture no test case, which is process-owned."
Class {
	#name : #ToolSessionTest,
	#superclass : #TestCase,
	#instVars : [ 'connection' ],
	#category : 'Web-Tools'
}

{ #category : #fixtures }
ToolSessionTest class >> familyLendingFrom: aFootprint [
	"The family test's fork (ADR-020 N.2, I.8; F-34.3-091's pattern): it names itself
	toolFamilyOwner and, inside Transaction atomic:, lends aFootprint — its own ordinary lease's,
	read-only delegable — read-only to the three members of a parallelCollect:, a transaction-local
	grant the operation holds; each member names itself toolC<i> and answers i, toolC0 under a
	speculation window (ADR-020 J.2) after #toolC0Held, which the family test holds until toolC1
	has completed ahead of it. Answers #committed."
	Processor activeProcess name: 'toolFamilyOwner'.
	Transaction atomic: [
		#(0 1 2)
			parallelCollect: [ :i |
				Processor activeProcess name: 'toolC' , i printString.
				(i = 0 and: [ RuntimeDiagnostics speculationWindow > 0 ]) ifTrue: [ Checkpoint reach: #toolC0Held ].
				i ]
			under: (BorrowRequest readOnly: aFootprint) ].
	^ #committed
]

{ #category : #running }
ToolSessionTest >> setUp [
	connection := RecordingConnection new
]

{ #category : #support }
ToolSessionTest >> runSession [
	(ToolSession on: connection) run.
	^ connection sentObjects
]

{ #category : #tests }
ToolSessionTest >> testEvaluatesAndAnswersThePrintString [
	| replies reply |
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	replies := self runSession.
	self assert: replies size equals: 1.
	reply := replies at: 1.
	self assert: (reply at: 'id') equals: 1.
	self assert: ((reply at: 'result') at: 'printString') equals: '7'.
	self assert: ((reply at: 'result') at: 'className') size > 0.
	self deny: (reply includesKey: 'error')
]

{ #category : #tests }
ToolSessionTest >> testReportsFailedEvaluations [
	| reply |
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "1 / 0"}}'.
	reply := self runSession at: 1.
	self assert: (reply at: 'id') equals: 2.
	self assert: ((reply at: 'error') at: 'tag') equals: 'evaluationFailed'.
	self assert: ((reply at: 'error') at: 'text') size > 0.
	self deny: (reply includesKey: 'result')
]

{ #category : #tests }
ToolSessionTest >> testReportsBoundaryCaptureWarnings [
	"Slice A13: a var cell captured by a future without a snapshot is warned about beside the
	result, and beside the failure the evaluation then meets; a clean evaluation has no
	warnings."
	| replies warnings |
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "| var n | n := 1. [ n + 1 ] futureUnder: #(n). n"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "| var n | n := 1. [ n + 1 ] future value"}}'.
	connection queue: '{"id": 3, "op": "eval.evaluate", "args": {"source": "[ 3 + 4 ] future value"}}'.
	replies := self runSession.
	self assert: replies size equals: 3.
	self assert: (((replies at: 1) at: 'result') at: 'printString') equals: '1'.
	self deny: (((replies at: 1) at: 'result') includesKey: 'warnings').
	warnings := ((replies at: 2) at: 'error') at: 'warnings'.
	self assert: warnings size equals: 1.
	self assert: ((warnings at: 1) includesSubstring: 'captures the var cell n without a snapshot').
	self assert: (((replies at: 2) at: 'error') at: 'tag') equals: 'evaluationFailed'.
	self assert: ((((replies at: 2) at: 'error') at: 'text') includesSubstring: 'InvalidCapture: the block cannot be spawned: it captures the var cell n').
	self assert: (((replies at: 3) at: 'result') at: 'printString') equals: '7'.
	self deny: (((replies at: 3) at: 'result') includesKey: 'warnings')
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownOperationsAndBadRequests [
	| replies |
	connection queue: '{"id": 3, "op": "nope.nothing", "args": {}}'.
	connection queue: 'this is not JSON'.
	connection queue: '{"id": 5, "op": 7}'.
	connection queue: '{"id": 6, "op": "eval.evaluate", "args": {}}'.
	connection queue: '[1, 2]'.
	replies := self runSession.
	self assert: replies size equals: 5.
	self assert: (((replies at: 1) at: 'error') at: 'tag') equals: 'unknownOperation'.
	self assert: ((replies at: 1) at: 'id') equals: 3.
	self assert: (((replies at: 2) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: ((replies at: 2) at: 'id') isNil.
	self assert: (((replies at: 3) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: ((replies at: 3) at: 'id') equals: 5.
	self assert: (((replies at: 4) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 5) at: 'error') at: 'tag') equals: 'badRequest'
]

{ #category : #tests }
ToolSessionTest >> testAnswersPings [
	connection queue: '{"id": 4, "op": "session.ping", "args": {}}'.
	self assert: ((self runSession at: 1) at: 'result') equals: 'pong'
]

{ #category : #tests }
ToolSessionTest >> testPushesTranscriptOutputWhileSubscribed [
	"The fan-out of ADR-017 J driven step by step in one process: transcript.subscribe subscribes
	the session's own SharedQueue with the Transcript service, and an evaluation's output reaches
	it once the service has handled the write (Transcript flush, a request answered after every
	message this process sent before it); the session's pump pushes it. One transcript.output
	event carries 'first light'; 'unheard' is written after transcript.unsubscribe."
	| session replies events |
	session := ToolSession on: connection.
	connection queue: '{"id": 1, "op": "transcript.subscribe", "args": {}}'.
	session step.
	self assert: session isSubscribed.
	self assert: session transcriptQueue notNil.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "Transcript show: ''first light''"}}'.
	session step.
	Transcript flush.
	self deny: session transcriptQueue isEmpty.
	self assert: session pump.
	connection queue: '{"id": 3, "op": "transcript.unsubscribe", "args": {}}'.
	session step.
	self deny: session isSubscribed.
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "Transcript show: ''unheard''"}}'.
	session step.
	Transcript flush.
	self assert: session transcriptQueue isEmpty.
	self assert: session pump.
	self deny: session step.
	replies := connection sentObjects.
	self assert: ((replies at: 1) at: 'result') equals: true.
	events := replies select: [:each | each includesKey: 'event'].
	self assert: events size equals: 1.
	self assert: ((events at: 1) at: 'event') equals: 'transcript.output'.
	self assert: ((((events at: 1) at: 'data') at: 'text') includesSubstring: 'first light').
	self assert: (replies select: [:each | each includesKey: 'id']) size equals: 4
]

{ #category : #tests }
ToolSessionTest >> testDropsQueuedOutputOnceUnsubscribed [
	"Output queued before the session unsubscribed is dropped at the next pump, and a session whose connection is gone reports it from pump and withdraws its subscription."
	| session |
	session := ToolSession on: connection.
	connection queue: '{"id": 1, "op": "transcript.subscribe", "args": {}}'.
	session step.
	Transcript show: 'late'; flush.
	self deny: session transcriptQueue isEmpty.
	session unsubscribeTranscript.
	self assert: session pump.
	self assert: session transcriptQueue isEmpty.
	self assert: (connection sentObjects select: [:each | each includesKey: 'event']) isEmpty.
	session subscribeTranscript.
	Transcript show: 'gone'; flush.
	connection close.
	self deny: session pump.
	self deny: session isSubscribed
]

{ #category : #support }
ToolSessionTest >> newLog [
	"The fixture's two shared cells: the stop count and whether a waitOn: turn started waiting."
	^ SharedStorage size: 2 initial: 0
]

{ #category : #support }
ToolSessionTest >> fixtureOn: aLog named: aString [
	^ (Actor spawn: ToolSessionActorFixture with: (ActorSpec build: [ :spec | spec name: aString; arguments: aLog ])) reference
]

{ #category : #tests }
ToolSessionTest >> testListsActorsAsDiagnostics [
	"diag.actors answers RuntimeDiagnostics actors as the page expects it (section 31.1; ADR-017 F.1): records with the nine keys, the actors that are not terminated first — among them the Transcript service, accepting, with its bounded mailbox — the counts of all of them, the records reclaimed so far and the actor table's capacity (RuntimeDiagnostics actorCounts, M4 slice 0)."
	| result actors transcript |
	result := (self replyTo: '{"id": 1, "op": "diag.actors", "args": {}}') at: 'result'.
	self assert: (result at: 'total') >= 2.
	self assert: (result at: 'terminated') <= (result at: 'total').
	self assert: (result at: 'reclaimed') isInteger.
	self assert: (result at: 'reclaimed') >= 0.
	self assert: (result at: 'capacity') >= (result at: 'total').
	actors := result at: 'actors'.
	self assert: actors size <= ToolSession diagnosticsLimit.
	transcript := actors detect: [ :each | (each at: 'name') = 'Transcript' ] ifNone: [ nil ].
	self assert: transcript notNil.
	self assert: 9 equals: transcript size.
	self assert: 'accepting' equals: (transcript at: 'state').
	self assert: 1024 equals: (transcript at: 'capacity').
	self assert: (transcript at: 'queued') isInteger.
	self assert: (transcript at: 'referenceHash') equals: Transcript service identityHash.
	self assert: (actors anySatisfy: [ :each | (each at: 'name') = 'SystemChangeNotifier' ])
]

{ #category : #tests }
ToolSessionTest >> testBoundsTheActorDiagnostics [
	"diag.actors answers at most limit records — the live actors first — and refuses a limit outside 1 to diagnosticsLimitMaximum: a session may hold as many actors as the actor table admits at once, each rendered as JSON by the session's task."
	| result var reply |
	result := (self replyTo: '{"id": 1, "op": "diag.actors", "args": {"limit": 1}}') at: 'result'.
	self assert: 1 equals: (result at: 'actors') size.
	self deny: ((result at: 'actors') first at: 'state') = 'terminated'.
	self assert: (result at: 'total') >= 1.
	reply := self replyTo: '{"id": 2, "op": "diag.actors", "args": {"limit": 0}}'.
	self assert: ((reply at: 'error') at: 'tag') equals: 'badRequest'.
	reply := self replyTo: '{"id": 3, "op": "diag.waitChains", "args": {"limit": "all"}}'.
	self assert: ((reply at: 'error') at: 'tag') equals: 'badRequest'
]

{ #category : #support }
ToolSessionTest >> chainOf: anActorName [
	"The chain diag.waitChains answers with an edge of anActorName's turn, or nil."
	| result |
	result := (self replyTo: '{"id": 1, "op": "diag.waitChains", "args": {}}') at: 'result'.
	self assert: (result at: 'cycles') <= (result at: 'total').
	^ (result at: 'chains') detect: [ :each | (each at: 'edges') anySatisfy: [ :e | (e at: 'actor') = anActorName ] ] ifNone: [ nil ]
]

{ #category : #tests }
ToolSessionTest >> testListsWaitChainsAsDiagnostics [
	"diag.waitChains answers RuntimeDiagnostics waitChains (section 31.1; ADR-017 F.2): a turn of an actor waiting on a future is a known edge with the actor's name, the wait kind and the producer's pid. The test waits for the turn through a shared cell and then asks a bounded number of times, never polling a snapshot in a loop."
	| flag log producer waiting var chain var attempts edge |
	flag := SharedStorage size: 1 initial: 0.
	log := self newLog.
	producer := [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #released ] future.
	waiting := self fixtureOn: log named: 'waitingForDiagnostics'.
	waiting send: #waitOn: with: producer.
	[ (log at: 2) = 0 ] whileTrue: [ Processor yield ].
	chain := nil.
	attempts := 0.
	[ chain isNil and: [ attempts < 20 ] ] whileTrue: [
		Processor yield.
		attempts := attempts + 1.
		chain := self chainOf: 'waitingForDiagnostics' ].
	flag at: 1 put: 1.
	self assert: chain notNil.
	self deny: (chain at: 'cycle').
	edge := (chain at: 'edges') detect: [ :e | (e at: 'actor') = 'waitingForDiagnostics' ].
	self assert: 7 equals: edge size.
	self assert: 'future' equals: (edge at: 'waitKind').
	self assert: (edge at: 'known').
	self assert: (edge at: 'targetPid') isInteger.
	self assert: #released equals: (waiting request: #waitOn: with: producer) value
]

{ #category : #tests }
ToolSessionTest >> testStopsTheListener [
	"server.stop answers true first and then sends #stop to the listener actor's reference (ADR-008, ADR-017 J); here the reference is a fixture's, which counts the message."
	| log listener session reply |
	log := self newLog.
	listener := self fixtureOn: log named: 'listenerStandIn'.
	session := ToolSession on: connection.
	session listener: listener.
	self assert: session listener == listener.
	connection queue: '{"id": 1, "op": "server.stop", "args": {}}'.
	session run.
	reply := connection sentObjects at: 1.
	self assert: (reply at: 'id') equals: 1.
	self assert: (reply at: 'result') equals: true.
	(listener request: #yourself) value.
	self assert: 1 equals: (log at: 1)
]

{ #category : #tests }
ToolSessionTest >> testM7OperationsAreUnavailableUntilTheirSlices [
	"ADR-021 D.1, D.3, D.5, D.7 (slice M7.0): every operation name M7's slices build answers
	unavailable, not unknownOperation, until its slice lands; the names the owner cut from 0.1
	(D37, question 6) stay unknown."
	ToolSession unavailableOperations doWithIndex: [ :op :i |
		| reply |
		reply := self replyTo: '{"id": ', i printString, ', "op": "', op, '", "args": {}}'.
		self assert: (reply at: 'id') equals: i.
		self assert: ((reply at: 'error') at: 'tag') equals: 'unavailable'.
		self assert: (((reply at: 'error') at: 'text') includesSubstring: op) ].
	#('diag.workers' 'lifecycle.actors' 'lifecycle.closeActor') do: [ :op |
		| reply |
		reply := self replyTo: '{"id": 1, "op": "', op, '", "args": {}}'.
		self assert: ((reply at: 'error') at: 'tag') equals: 'unknownOperation' ]
]

{ #category : #tests }
ToolSessionTest >> testStopWithoutAListenerIsUnavailable [
	| reply |
	reply := self replyTo: '{"id": 7, "op": "server.stop", "args": {}}'.
	self assert: (reply at: 'id') equals: 7.
	self assert: ((reply at: 'error') at: 'tag') equals: 'unavailable'
]

{ #category : #tests }
ToolSessionTest >> testListsProcessesAsDiagnostics [
	"diag.processes answers what RuntimeDiagnostics answers, as the page expects it: one row per process with the eight keys, the running one being this test's process in the default pool and outside any transaction (inTransaction, ADR-019 N), and the ten ledger counts under their names (section 31; ADR-011 H.10)."
	| result rows mine ledger |
	result := (self replyTo: '{"id": 1, "op": "diag.processes", "args": {}}') at: 'result'.
	rows := result at: 'processes'.
	self assert: rows size >= 1.
	mine := rows detect: [ :each | (each at: 'state') = 'running' ] ifNone: [ nil ].
	self assert: mine notNil.
	self assert: (mine at: 'pid') > 0.
	self assert: (mine at: 'steps') > 0.
	self assert: (mine at: 'waitKind') isNil.
	self assert: (mine at: 'band') isInteger.
	self assert: 'default' equals: (mine at: 'pool').
	self assert: (mine includesKey: 'name').
	self assert: false equals: (mine at: 'inTransaction').
	self assert: 8 equals: mine size.
	ledger := result at: 'ledger'.
	self assert: ledger size equals: 10.
	self assert: (ledger at: 'children') >= 1.
	self assert: (ledger at: 'childrenCapacity') >= (ledger at: 'children').
	self assert: (ledger at: 'regions') >= 1.
	self assert: (ledger includesKey: 'sharedStorages')
]

{ #category : #tests }
ToolSessionTest >> testAnswersTheSessionsOwnLifecycleFacts [
	"lifecycle.self answers the name and priority of the session's own process and nothing else (section 8.11.7)."
	| result |
	result := (self replyTo: '{"id": 1, "op": "lifecycle.self", "args": {}}') at: 'result'.
	self assert: result size equals: 2.
	self assert: (result at: 'name') equals: Processor activeProcess name.
	self assert: (result at: 'priority') equals: Processor activeProcess priority
]

{ #category : #tests }
ToolSessionTest >> testKeepsTheRegionsItsEvaluationsAnswer [
	"lifecycle.regions (ADR-018 K; section 4.16.7's second treatment): the session keeps the OwnedRegion an evaluation answers — no other value — and describes it as its owner, this session's process, sees it: its id, its sealing, its registrations (a subregion; a range with its bounds and its target's class; both valid) and the ordinary grants lent from it now, none outside a lending operation."
	| replies regions region registrations subregion range |
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "| region box items | region := OwnedRegion create. box := region allocateDuring: [ Array new: 4 ]. items := region allocateDuring: [ Array new: 8 ]. region registerSubregionContaining: { box }. region registerRangeOf: items from: 1 length: 4. region"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	connection queue: '{"id": 3, "op": "lifecycle.regions", "args": {}}'.
	replies := self runSession.
	self assert: 3 equals: replies size.
	self assert: 'OwnedRegion' equals: (((replies at: 1) at: 'result') at: 'className').
	regions := (replies at: 3) at: 'result'.
	self assert: 1 equals: (regions at: 'kept').
	self assert: ToolSession keptRegionsLimit equals: (regions at: 'limit').
	self assert: 1 equals: (regions at: 'regions') size.
	region := (regions at: 'regions') first.
	self assert: 'owned' equals: (region at: 'kind').
	self assert: (region at: 'owner').
	self deny: (region at: 'sealed').
	self assert: ((((replies at: 1) at: 'result') at: 'printString') includesSubstring: (region at: 'id') printString).
	self assert: #() equals: (region at: 'grants').
	registrations := region at: 'registrations'.
	self assert: 2 equals: registrations size.
	subregion := registrations detect: [ :each | (each at: 'kind') = 'subregion' ].
	range := registrations detect: [ :each | (each at: 'kind') = 'range' ].
	self assert: (subregion at: 'valid').
	self assert: (subregion at: 'first') isNil.
	self assert: (range at: 'valid').
	self assert: 1 equals: (range at: 'first').
	self assert: 4 equals: (range at: 'length').
	self assert: 'Array' equals: (range at: 'target')
]

{ #category : #tests }
ToolSessionTest >> testBoundsTheKeptRegions [
	"A session keeps at most keptRegionsLimit regions, each once, and drops the oldest; lifecycle.regions lists them newest first."
	| session region ids |
	session := ToolSession on: connection.
	region := OwnedRegion create.
	session keepIfRegion: region; keepIfRegion: region; keepIfRegion: 42.
	self assert: { region } equals: session keptRegions.
	1 to: ToolSession keptRegionsLimit do: [ :each | session keepIfRegion: OwnedRegion create ].
	self assert: ToolSession keptRegionsLimit equals: session keptRegions size.
	self deny: (session keptRegions includes: region).
	ids := (session regionsDescription at: 'regions') collect: [ :each | each at: 'id' ].
	self assert: session keptRegions last descriptor regionId equals: ids first.
	self assert: session keptRegions first descriptor regionId equals: ids last.
	self assert: ids first > ids last
]

{ #category : #support }
ToolSessionTest >> keysOf: aDictionary [
	"The keys of aDictionary, sorted, as an Array."
	^ aDictionary keys sorted
]

{ #category : #support }
ToolSessionTest >> regionsReplyKeeping: someRegions [
	"The result of lifecycle.regions asked through the protocol — over a fresh RecordingConnection — of a session of this process that keeps someRegions, oldest first."
	| session |
	connection := RecordingConnection new.
	connection queue: '{"id": 9, "op": "lifecycle.regions", "args": {}}'.
	session := ToolSession on: connection.
	someRegions do: [ :each | session keepIfRegion: each ].
	session run.
	^ connection sentObjects first at: 'result'
]

{ #category : #tests }
ToolSessionTest >> testKeepsASharedRegionItManages [
	"lifecycle.regions over a SharedRegion the session's task created (ADR-019 J.9; section 4.14.5, section 4.16.7's second treatment): the session keeps it as it keeps an OwnedRegion — the two listed newest first, each with its kind — and describes it as its manager sees it: managed, never sealed, its id (the descriptor its control names), its registrations (a subregion; a range with its bounds and its target's class) and the ordinary grants its manager lends from it now: none outside a lending operation, and while a scope's child borrows the subregion exclusively — held at a checkpoint — the one grant, exclusive over a subregion, with the borrower's pid, active. Once the scope has joined, nothing is lent."
	| session replies regions shared owned sharedId registrations range script footprint var holderPid var lending lent grant after |
	session := ToolSession on: connection.
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "OwnedRegion create"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "| shared box counters | shared := SharedRegion create. box := shared allocateDuring: [ Array new: 4 ]. counters := shared allocateDuring: [ Array new: 8 ]. shared registerSubregionContaining: { box }. shared control registerRangeOf: counters from: 1 length: 4. shared"}}'.
	connection queue: '{"id": 3, "op": "lifecycle.regions", "args": {}}'.
	session run.
	replies := connection sentObjects.
	self assert: 3 equals: replies size.
	self assert: 'SharedRegion' equals: (((replies at: 2) at: 'result') at: 'className').
	self assert: 'a SharedRegion' equals: (((replies at: 2) at: 'result') at: 'printString').
	regions := (replies at: 3) at: 'result'.
	self assert: 2 equals: (regions at: 'kept').
	self assert: 2 equals: (regions at: 'regions') size.
	shared := (regions at: 'regions') first.
	owned := (regions at: 'regions') last.
	self assert: #('grants' 'id' 'kind' 'managed' 'registrations' 'sealed') equals: (self keysOf: shared).
	self assert: #('grants' 'id' 'kind' 'owner' 'registrations' 'sealed') equals: (self keysOf: owned).
	self assert: 'shared' equals: (shared at: 'kind').
	self assert: 'owned' equals: (owned at: 'kind').
	self assert: (shared at: 'managed').
	self deny: (shared at: 'sealed').
	sharedId := session keptRegions last descriptor regionId.
	self assert: sharedId equals: (shared at: 'id').
	self deny: (owned at: 'id') = sharedId.
	self assert: #() equals: (shared at: 'grants').
	registrations := shared at: 'registrations'.
	self assert: #('range' 'subregion') equals: (registrations collect: [ :each | each at: 'kind' ]) sorted.
	self assert: (registrations allSatisfy: [ :each | each at: 'valid' ]).
	range := registrations detect: [ :each | (each at: 'kind') = 'range' ].
	self assert: { 1. 4. 'Array' } equals: { range at: 'first'. range at: 'length'. range at: 'target' }.
	"The lending: the session's task, the manager, lends the subregion to a scope's child, which
	the script holds at a checkpoint until this process has asked lifecycle.regions of a session
	keeping the same regions."
	footprint := session keptRegions last registeredFootprints detect: [ :each | each kind == #subregion ].
	script := ScheduleScript named: #toolSessionSharedLending.
	script checkpoint: #toolSharedLent for: 'toolSharedBorrower'.
	script checkpoint: #toolSharedLooked.
	script order: #toolSharedLooked before: #toolSharedLent.
	self runSchedule: script during: [
		lending := TaskScope run: [ :scope | | seen |
			scope
				fork: [
					Processor activeProcess name: 'toolSharedBorrower'.
					Checkpoint reach: #toolSharedLent.
					#returned ]
				under: (BorrowRequest exclusive: footprint).
			self waitUntil: [ self isProcessNamed: 'toolSharedBorrower' waitingOn: #checkpoint ].
			holderPid := self pidOf: 'toolSharedBorrower'.
			seen := self regionsReplyKeeping: session keptRegions.
			Checkpoint reach: #toolSharedLooked.
			scope join.
			seen ] ].
	lent := (lending at: 'regions') first.
	self assert: 'shared' equals: (lent at: 'kind').
	self assert: 2 equals: (lent at: 'registrations') size.
	self assert: 1 equals: (lent at: 'grants') size.
	grant := (lent at: 'grants') first.
	self assert: #('footprintKind' 'holderPid' 'mode' 'state') equals: (self keysOf: grant).
	self assert: { 'exclusive'. 'subregion'. holderPid. 'active' }
		equals: { grant at: 'mode'. grant at: 'footprintKind'. grant at: 'holderPid'. grant at: 'state' }.
	self assert: #() equals: (((lending at: 'regions') last) at: 'grants').
	after := (session regionsDescription at: 'regions') first.
	self assert: #() equals: (after at: 'grants').
	self assert: 2 equals: (after at: 'registrations') size
]

{ #category : #tests }
ToolSessionTest >> testDescribesASharedRegionItDoesNotManage [
	"A SharedRegion another process created and handed over (ADR-019 J.1, J.9; section 4.14.5: the region is a boundary-shareable capability, its management capability owner-bound): the session keeps the one an evaluation answers, and describes it as any holder may know it — kind shared, never sealed, not managed — without its id, registrations or grants, which are its manager's to inspect, although that manager registered a subregion. The session's task may still allocate into it, as any holder may."
	| session replies regions region kept |
	session := ToolSession on: connection.
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "[ | region | region := SharedRegion create. region registerSubregionContaining: { region allocateDuring: [ Array new: 2 ] }. region ] future value"}}'.
	connection queue: '{"id": 2, "op": "lifecycle.regions", "args": {}}'.
	session run.
	replies := connection sentObjects.
	self assert: 2 equals: replies size.
	self assert: 'SharedRegion' equals: (((replies at: 1) at: 'result') at: 'className').
	regions := (replies at: 2) at: 'result'.
	self assert: 1 equals: (regions at: 'kept').
	region := (regions at: 'regions') first.
	self assert: #('grants' 'id' 'kind' 'managed' 'registrations' 'sealed') equals: (self keysOf: region).
	self assert: { 'shared'. false. false. nil. nil. nil }
		equals: { region at: 'kind'. region at: 'managed'. region at: 'sealed'. region at: 'id'. region at: 'registrations'. region at: 'grants' }.
	kept := session keptRegions first.
	self assert: #OwnershipError equals: ([ kept control. #managed ] on: OwnershipError do: [ :e | e return: #OwnershipError ]).
	self assert: 3 equals: (kept allocateDuring: [ Array new: 3 ]) size
]

{ #category : #tests }
ToolSessionTest >> testBoundsOwnedAndSharedRegionsTogether [
	"keptRegionsLimit bounds the regions of both kinds together (ADR-019 J.9): a SharedRegion is kept once, counts toward the bound as an OwnedRegion does and is dropped first when it is the oldest, a newer one taking the place of the oldest owned region; lifecycle.regions lists the kinds newest first. No other value is kept — region 0, the boot shared region, has no SharedRegion (ADR-019 J.8), so a global or a class, its objects, are not regions."
	| session shared newer kinds |
	session := ToolSession on: connection.
	shared := SharedRegion create.
	session keepIfRegion: shared; keepIfRegion: shared; keepIfRegion: Smalltalk; keepIfRegion: Transcript; keepIfRegion: Array.
	self assert: { shared } equals: session keptRegions.
	1 to: ToolSession keptRegionsLimit - 1 do: [ :each | session keepIfRegion: OwnedRegion create ].
	self assert: ToolSession keptRegionsLimit equals: session keptRegions size.
	self assert: shared == session keptRegions first.
	session keepIfRegion: OwnedRegion create.
	self deny: (session keptRegions includes: shared).
	newer := SharedRegion create.
	session keepIfRegion: newer.
	self assert: ToolSession keptRegionsLimit equals: session keptRegions size.
	self assert: newer == session keptRegions last.
	kinds := (session regionsDescription at: 'regions') collect: [ :each | each at: 'kind' ].
	self assert: ToolSession keptRegionsLimit equals: kinds size.
	self assert: 'shared' equals: kinds first.
	self assert: 1 equals: (kinds select: [ :each | each = 'shared' ]) size.
	self assert: (kinds allButFirst allSatisfy: [ :each | each = 'owned' ])
]

{ #category : #tests }
ToolSessionTest >> testShowsNoAttemptOfASharedRegion [
	"Section 4.16.7's second treatment for a shared region (ADR-019 J.9, N): while a transaction that allocated into a kept SharedRegion and wrote one of its objects is held in progress at a checkpoint, lifecycle.regions shows the region's ordinary state only — its registration, nothing lent, no further key —, while diag.attempts lists the attempt; its commit then publishes the write."
	| shared box script var holder var description var attempts region |
	shared := SharedRegion create.
	box := shared allocateDuring: [ Array new: 2 ].
	shared registerSubregionContaining: { box }.
	script := ScheduleScript named: #toolSessionSharedAttempt.
	script checkpoint: #toolSharedAttemptHeld for: 'toolSharedAttempt'.
	script checkpoint: #toolSharedAttemptLooked.
	script order: #toolSharedAttemptLooked before: #toolSharedAttemptHeld.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'toolSharedAttempt'.
			Transaction atomic: [
				box at: 1 put: (shared allocateDuring: [ Array with: #tentative ]).
				Checkpoint reach: #toolSharedAttemptHeld.
				#held ] ] future.
		self waitUntil: [ self isProcessNamed: 'toolSharedAttempt' waitingOn: #checkpoint ].
		description := self regionsReplyKeeping: { shared }.
		attempts := (self replyTo: '{"id": 1, "op": "diag.attempts", "args": {}}') at: 'result'.
		Checkpoint reach: #toolSharedAttemptLooked.
		self assert: #held equals: holder value ].
	self assert: 1 equals: (description at: 'kept').
	region := (description at: 'regions') first.
	self assert: #('grants' 'id' 'kind' 'managed' 'registrations' 'sealed') equals: (self keysOf: region).
	self assert: (region at: 'managed').
	self assert: #() equals: (region at: 'grants').
	self assert: 1 equals: (region at: 'registrations') size.
	self assert: (self attemptNamed: 'toolSharedAttempt' in: attempts) notNil.
	self assert: #tentative equals: ((box at: 1) at: 1)
]

{ #category : #tests }
ToolSessionTest >> testListsAGrantOverASharedRegionAsDiagnostics [
	"diag.grants lists a grant over a shared region among the rest, read generically as every lease (ADR-019 N, J.9; ADR-018 K): while a scope's child — held at a checkpoint — borrows a registered range of a shared region's object read-only, its lease is listed with its kind, class, state, holder (pid and name), depth and coverage, the holder pid the one SharedRegion >> grants names to the manager; once the scope has joined, no lease of that holder is left. The record does not name the region it covers."
	| shared counters footprint script var managerView var diagnostics record grant |
	shared := SharedRegion create.
	counters := shared allocateDuring: [ Array new: 8 ].
	footprint := shared control registerRangeOf: counters from: 3 length: 2.
	script := ScheduleScript named: #toolSessionSharedLease.
	script checkpoint: #toolSharedLeaseHeld for: 'toolSharedReader'.
	script checkpoint: #toolSharedLeaseLooked.
	script order: #toolSharedLeaseLooked before: #toolSharedLeaseHeld.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [
					Processor activeProcess name: 'toolSharedReader'.
					Checkpoint reach: #toolSharedLeaseHeld.
					#read ]
				under: (BorrowRequest readOnly: footprint).
			self waitUntil: [ self isProcessNamed: 'toolSharedReader' waitingOn: #checkpoint ].
			managerView := shared grants.
			diagnostics := (self replyTo: '{"id": 1, "op": "diag.grants", "args": {}}') at: 'result'.
			Checkpoint reach: #toolSharedLeaseLooked.
			scope join ] ].
	self assert: 1 equals: managerView size.
	grant := managerView first.
	record := ((diagnostics at: 'leases') at: 'records') detect: [ :each | (each at: 'holderName') = 'toolSharedReader' ] ifNone: [ nil ].
	self assert: record notNil.
	self assert: { 'readOnly'. 'ordinary'. 'active'. grant at: 3. 0. 'range' }
		equals: { record at: 'kind'. record at: 'class'. record at: 'state'. record at: 'holderPid'. record at: 'depth'. record at: 'coverage' }.
	self assert: ((((diagnostics at: 'leases') at: 'byCoverage') at: 'range') >= 1).
	diagnostics := (self replyTo: '{"id": 2, "op": "diag.grants", "args": {}}') at: 'result'.
	self deny: (((diagnostics at: 'leases') at: 'records') anySatisfy: [ :each | (each at: 'holderPid') = (grant at: 3) ])
]

{ #category : #support }
ToolSessionTest >> grantsWithWaitingScopes: nested limit: aLimit [
	"The result of diag.grants { limit } asked while this process owns a task scope with one member waiting — and, when nested is true, a second scope inside it with a waiting member of its own; the members are released and the scopes joined before this answers."
	| flag request |
	flag := SharedStorage size: 1 initial: 0.
	request := '{"id": 1, "op": "diag.grants", "args": {"limit": ', aLimit printString, '}}'.
	^ TaskScope run: [ :scope | | answer |
		scope fork: [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ] ].
		answer := nested
			ifTrue: [ TaskScope run: [ :inner | | inside |
				inner fork: [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ] ].
				inside := (self replyTo: request) at: 'result'.
				flag at: 1 put: 1.
				inner join.
				inside ] ]
			ifFalse: [ (self replyTo: request) at: 'result' ].
		flag at: 1 put: 1.
		scope join.
		answer ]
]

{ #category : #tests }
ToolSessionTest >> testListsScopesAndLeasesAsDiagnostics [
	"diag.grants (ADR-018 K; section 31): this process's open task scope with its one unsettled member is listed with the owner's pid and process name, beside the lease diagnostics — counted as the ledger counts them, none here: this test lends nothing — and the ledger's structured counts; once the scope has exited its record is gone."
	| result scopes record leases ledger after |
	result := self grantsWithWaitingScopes: false limit: 50.
	scopes := result at: 'scopes'.
	self assert: (scopes at: 'total') >= 1.
	self assert: (scopes at: 'unsettled') >= 1.
	self assert: ((scopes at: 'byKind') at: 'scope') >= 1.
	record := (scopes at: 'records') detect: [ :each | (each at: 'kind') = 'scope' and: [ (each at: 'state') = 'open' ] ] ifNone: [ nil ].
	self assert: record notNil.
	self assert: (record at: 'ownerPid') isInteger.
	self assert: Processor activeProcess name equals: (record at: 'ownerName').
	self assert: 1 equals: (record at: 'positions').
	self assert: 1 equals: (record at: 'unsettled').
	self deny: (record at: 'cancelled').
	self assert: 7 equals: record size.
	leases := result at: 'leases'.
	ledger := result at: 'ledger'.
	self assert: (ledger at: 'leases') equals: (leases at: 'total').
	self assert: (leases at: 'records') size <= (leases at: 'total').
	self assert: (leases includesKey: 'maxDepth').
	#('regions' 'leases' 'leasesCapacity' 'scopes' 'aggregatesCapacity' 'temporaryFootprints') do: [ :key |
		self assert: (ledger at: key) isInteger ].
	self assert: (ledger at: 'scopes') >= 1.
	self assert: (ledger at: 'leasesCapacity') > 0.
	after := ((self replyTo: '{"id": 2, "op": "diag.grants", "args": {}}') at: 'result') at: 'scopes'.
	self deny: ((after at: 'records') anySatisfy: [ :each | (each at: 'ownerPid') = (record at: 'ownerPid') ])
]

{ #category : #tests }
ToolSessionTest >> testBoundsTheGrantDiagnostics [
	"diag.grants answers at most limit records of each kind, the open scopes first, with the totals of all of them, and refuses a limit outside 1 to diagnosticsLimitMaximum."
	| scopes var reply |
	scopes := (self grantsWithWaitingScopes: true limit: 1) at: 'scopes'.
	self assert: (scopes at: 'total') >= 2.
	self assert: 1 equals: (scopes at: 'records') size.
	self assert: 'open' equals: ((scopes at: 'records') first at: 'state').
	reply := self replyTo: '{"id": 3, "op": "diag.grants", "args": {"limit": 0}}'.
	self assert: ((reply at: 'error') at: 'tag') equals: 'badRequest'.
	reply := self replyTo: '{"id": 4, "op": "diag.grants", "args": {"limit": "all"}}'.
	self assert: ((reply at: 'error') at: 'tag') equals: 'badRequest'
]

{ #category : #tests }
ToolSessionTest >> testReadsDiagnosticRecordsItDoesNotKnow [
	"Diagnostic records are read generically (ADR-018 K; WS-A8's allocation leases and any later field): an element beyond the known names appears under field<n> (a lease record's seventh is named transaction since WS-E7.1, ADR-020 I.8), a Symbol as its String, an Array element by element, and a value that is no nil, Boolean, number, String or Array of those as its class name only, never its printString (section 31.1)."
	| session secret record |
	session := ToolSession on: connection.
	secret := OrderedCollection new.
	secret add: 'contents'.
	record := session
		describeRecord: { #allocation. #ordinary. #active. 7. 0. #fresh. 4096. #(#a 1). secret }
		named: ToolSession leaseFieldNames.
	self assert: 9 equals: record size.
	self assert: 'allocation' equals: (record at: 'kind').
	self assert: 7 equals: (record at: 'holderPid').
	self assert: 'fresh' equals: (record at: 'coverage').
	self assert: 4096 equals: (record at: 'transaction').
	self assert: #('a' 1) equals: (record at: 'field8').
	self assert: '<OrderedCollection>' equals: (record at: 'field9').
	self deny: ((Json render: record) includesSubstring: 'contents')
]

{ #category : #support }
ToolSessionTest >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
ToolSessionTest >> isProcessNamed: aString waitingOn: aKind [
	"Whether a live process named aString is parked on a wait of aKind (RuntimeDiagnostics processes rows { pid. name. band. state. waitKind. steps. pool. inTransaction })."
	^ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ]
]

{ #category : #support }
ToolSessionTest >> pidOf: aString [
	"The pid of the live process named aString; a parked process's row names it (a running one's record is out of its slot under the parallel executor)."
	^ (RuntimeDiagnostics processes detect: [ :row | (row at: 2) = aString ]) at: 1
]

{ #category : #support }
ToolSessionTest >> attemptNamed: aString in: aResult [
	"The record of the diag.attempts result aResult whose process is named aString, or nil."
	^ (aResult at: 'attempts') detect: [ :each | (each at: 'name') = aString ] ifNone: [ nil ]
]

{ #category : #support }
ToolSessionTest >> edgeOfPid: aPid in: aResult [
	"The edge of the diag.waitChains result aResult whose waiting process has aPid, or nil."
	(aResult at: 'chains') do: [ :chain |
		(chain at: 'edges') do: [ :edge | (edge at: 'pid') = aPid ifTrue: [ ^ edge ] ] ].
	^ nil
]

{ #category : #tests }
ToolSessionTest >> testListsProvisionalAttemptsAsDiagnostics [
	"diag.attempts (ADR-019 N; section 31, section 4.16.7: provisional transactional state shown only as diagnostics): an attempt held at a checkpoint inside its body — TransactionTest's held attempt: two writes to an owned Array, a read of one cell and a write of another — is listed with the keys of RuntimeDiagnostics attempts and its depth in the tree (ADR-020 N.1, N.2): its pid and process name, no retry, parked on a checkpoint, one read, one buffered write and two undo entries, no transaction-local grant, no layer, no member part and no family, depth 0; the totals count it by state, no family and no member, and diag.processes marks its process inTransaction and no other. Once it has committed it is neither listed nor marked."
	| cell other script var holder var result var rows record marked |
	cell := SharedStorage size: 1 initial: 0.
	other := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #toolSessionAttempts.
	script checkpoint: #toolHeldInside for: 'toolHeld'.
	script checkpoint: #toolLooked.
	script order: #toolLooked before: #toolHeldInside.
	self runSchedule: script during: [
		holder := [ | owned |
			Processor activeProcess name: 'toolHeld'.
			owned := Array new: 2.
			Transaction atomic: [
				owned at: 1 put: 1; at: 2 put: 2.
				other at: 1 put: (cell at: 1) + 1.
				Checkpoint reach: #toolHeldInside.
				#held ] ] future.
		self waitUntil: [ self isProcessNamed: 'toolHeld' waitingOn: #checkpoint ].
		result := (self replyTo: '{"id": 1, "op": "diag.attempts", "args": {}}') at: 'result'.
		rows := ((self replyTo: '{"id": 2, "op": "diag.processes", "args": {}}') at: 'result') at: 'processes'.
		Checkpoint reach: #toolLooked.
		self assert: #held equals: holder value ].
	self assert: 1 equals: (result at: 'total').
	self assert: 1 equals: ((result at: 'byState') at: 'parked').
	self assert: 0 equals: (result at: 'retries').
	self assert: 1 equals: (result at: 'attempts') size.
	record := self attemptNamed: 'toolHeld' in: result.
	self assert: record notNil.
	self assert: 18 equals: record size.
	self assert: { 0. 'parked'. 'checkpoint'. 1. 1. 2 }
		equals: { record at: 'retries'. record at: 'state'. record at: 'waitKind'. record at: 'reads'. record at: 'redo'. record at: 'undo' }.
	self assert: { 0. 0. 0 } equals: { record at: 'grants'. record at: 'layers'. record at: 'depth' }.
	self assert: (#('parent' 'position' 'mode' 'member' 'outcome' 'reexecutions' 'family') allSatisfy: [ :key | (record at: key) isNil ]).
	self assert: { 0. 0 } equals: { result at: 'families'. result at: 'members' }.
	marked := rows select: [ :each | each at: 'inTransaction' ].
	self assert: 1 equals: marked size.
	self assert: 'toolHeld' equals: (marked first at: 'name').
	self assert: (record at: 'pid') equals: (marked first at: 'pid').
	self assert: 1 equals: (other at: 1).
	result := (self replyTo: '{"id": 3, "op": "diag.attempts", "args": {}}') at: 'result'.
	self assert: (self attemptNamed: 'toolHeld' in: result) isNil.
	rows := ((self replyTo: '{"id": 4, "op": "diag.processes", "args": {}}') at: 'result') at: 'processes'.
	self deny: (rows anySatisfy: [ :each | each at: 'inTransaction' ])
]

{ #category : #tests }
ToolSessionTest >> testBoundsTheAttemptDiagnostics [
	"diag.attempts answers at most limit records in the order of RuntimeDiagnostics attempts, the oldest transaction first, with the totals of all of them, and refuses a limit outside 1 to diagnosticsLimitMaximum (ADR-019 N: bounded, oldest first)."
	| script var older var newer var limited |
	script := ScheduleScript named: #toolSessionBoundedAttempts.
	script checkpoint: #toolOlderHeld for: 'toolOlder'.
	script checkpoint: #toolNewerHeld for: 'toolNewer'.
	script checkpoint: #toolBoundLooked.
	script order: #toolBoundLooked before: #toolOlderHeld.
	script order: #toolBoundLooked before: #toolNewerHeld.
	self runSchedule: script during: [
		older := [
			Processor activeProcess name: 'toolOlder'.
			Transaction atomic: [ Checkpoint reach: #toolOlderHeld. #older ] ] future.
		self waitUntil: [ self isProcessNamed: 'toolOlder' waitingOn: #checkpoint ].
		newer := [
			Processor activeProcess name: 'toolNewer'.
			Transaction atomic: [ Checkpoint reach: #toolNewerHeld. #newer ] ] future.
		self waitUntil: [ self isProcessNamed: 'toolNewer' waitingOn: #checkpoint ].
		limited := (self replyTo: '{"id": 1, "op": "diag.attempts", "args": {"limit": 1}}') at: 'result'.
		Checkpoint reach: #toolBoundLooked.
		self assert: #older equals: older value.
		self assert: #newer equals: newer value ].
	self assert: 2 equals: (limited at: 'total').
	self assert: 2 equals: ((limited at: 'byState') at: 'parked').
	self assert: 1 equals: (limited at: 'attempts') size.
	self assert: 'toolOlder' equals: ((limited at: 'attempts') first at: 'name').
	#('{"id": 2, "op": "diag.attempts", "args": {"limit": 0}}'
	  '{"id": 3, "op": "diag.attempts", "args": {"limit": "all"}}'
	  '{"id": 4, "op": "diag.attempts", "args": {"limit": 1001}}') do: [ :request |
		self assert: 'badRequest' equals: (((self replyTo: request) at: 'error') at: 'tag') ]
]

{ #category : #tests }
ToolSessionTest >> testShowsNoAttemptUnderLifecycle [
	"Section 4.16.7's second treatment for transactions (ADR-019 N): while a transaction is held in progress, the logical operations show nothing of it — lifecycle.self answers this process's name and priority only, lifecycle.regions the regions the session keeps only, and no lifecycle operation lists attempts (lifecycle.attempts is unknown) —, while diag.attempts lists it."
	| script var holder var replies |
	script := ScheduleScript named: #toolSessionLifecycle.
	script checkpoint: #toolLifecycleHeld for: 'toolLifecycleHeld'.
	script checkpoint: #toolLifecycleLooked.
	script order: #toolLifecycleLooked before: #toolLifecycleHeld.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'toolLifecycleHeld'.
			Transaction atomic: [ Checkpoint reach: #toolLifecycleHeld. #held ] ] future.
		self waitUntil: [ self isProcessNamed: 'toolLifecycleHeld' waitingOn: #checkpoint ].
		connection := RecordingConnection new.
		connection queue: '{"id": 1, "op": "lifecycle.self", "args": {}}'.
		connection queue: '{"id": 2, "op": "lifecycle.regions", "args": {}}'.
		connection queue: '{"id": 3, "op": "lifecycle.attempts", "args": {}}'.
		connection queue: '{"id": 4, "op": "diag.attempts", "args": {}}'.
		replies := self runSession.
		Checkpoint reach: #toolLifecycleLooked.
		self assert: #held equals: holder value ].
	self assert: 4 equals: replies size.
	self assert: #('name' 'priority') equals: ((replies at: 1) at: 'result') keys sorted asArray.
	self assert: #('kept' 'limit' 'regions') equals: ((replies at: 2) at: 'result') keys sorted asArray.
	self assert: #() equals: (((replies at: 2) at: 'result') at: 'regions').
	self assert: 'unknownOperation' equals: (((replies at: 3) at: 'error') at: 'tag').
	self assert: (self attemptNamed: 'toolLifecycleHeld' in: ((replies at: 4) at: 'result')) notNil
]

{ #category : #tests }
ToolSessionTest >> testWaitChainsShowAWaitingAccessAndItsCycle [
	"The #access edge as diag.waitChains answers it for the page (ADR-019 I.4; section 31: a waiting shared-storage access is presented 'as a known dependency on the holders of the ordinary grants that suspend it', and a cycle of known dependencies is identified): a task waiting in awaitAt:put: under a child's read-only borrow has a known edge of wait kind access — no actor, request or target — to the borrower's pid; once the borrower waits for the waiter's task the chain is a cycle, which a limit of one answers first, the borrower's edge a future produced by the waiter. Cancelling the waiter breaks it, the cell unchanged."
	| control ref handoff var waiterPid var holderPid var chains access future |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	handoff := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope | | w |
		scope
			fork: [
				Processor activeProcess name: 'toolAccessHolder'.
				handoff at: 2 put: #holding.
				[ (handoff at: 1) isNil ] whileTrue: [ Processor yield ].
				handoff at: 3 put: ([ (handoff at: 1) value. #completed ] on: Error do: [ :e | e return: #cancelled ]) ]
			under: (BorrowRequest readOnly: control footprint).
		self waitUntil: [ (handoff at: 2) = #holding ].
		w := Task execute: [ Processor activeProcess name: 'toolAccessWaiter'. ref awaitAt: 1 put: #w ].
		self waitUntil: [ self isProcessNamed: 'toolAccessWaiter' waitingOn: #access ].
		handoff at: 1 put: w observation.
		self waitUntil: [ self isProcessNamed: 'toolAccessHolder' waitingOn: #future ].
		waiterPid := self pidOf: 'toolAccessWaiter'.
		holderPid := self pidOf: 'toolAccessHolder'.
		chains := (self replyTo: '{"id": 1, "op": "diag.waitChains", "args": {"limit": 1}}') at: 'result'.
		w cancel.
		w awaitOutcome.
		scope join ].
	self assert: #cancelled equals: (handoff at: 3).
	self assert: 0 equals: (ref at: 1).
	self assert: (chains at: 'cycles') >= 1.
	self assert: 1 equals: (chains at: 'chains') size.
	self assert: ((chains at: 'chains') first at: 'cycle').
	access := self edgeOfPid: waiterPid in: chains.
	future := self edgeOfPid: holderPid in: chains.
	self assert: access notNil.
	self assert: 7 equals: access size.
	self assert: { 'access'. true. nil. nil. nil. holderPid }
		equals: { access at: 'waitKind'. access at: 'known'. access at: 'actor'. access at: 'request'. access at: 'target'. access at: 'targetPid' }.
	self assert: future notNil.
	self assert: { 'future'. true. waiterPid }
		equals: { future at: 'waitKind'. future at: 'known'. future at: 'targetPid' }
]

{ #category : #tests }
ToolSessionTest >> testListsAnAttemptWaitingForAccessAtItsRetryPoint [
	"ADR-019 I.3, I.4 and N as the processes tool reads them: a transaction whose awaitAt:put: a child's read-only borrow suspends rolls back and waits at its retry point — diag.attempts lists it retrying after one retry or more, with the wait kind access and no log; diag.processes marks its process inTransaction, waiting on access; diag.waitChains answers its known access edge to the borrower, which closes a cycle once it waits for the transaction's task. Cancelling the task at its retry point ends the transaction, the cell unchanged."
	| control ref handoff var waiterPid var holderPid var attempts var rows var chains record row edge |
	control := SharedStorage managedSize: 1 initial: 0.
	ref := control readWrite.
	handoff := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope | | w |
		scope
			fork: [
				Processor activeProcess name: 'toolRetryHolder'.
				handoff at: 2 put: #holding.
				[ (handoff at: 1) isNil ] whileTrue: [ Processor yield ].
				handoff at: 3 put: ([ (handoff at: 1) value. #completed ] on: Error do: [ :e | e return: #cancelled ]) ]
			under: (BorrowRequest readOnly: control footprint).
		self waitUntil: [ (handoff at: 2) = #holding ].
		w := Task execute: [
			Processor activeProcess name: 'toolRetryWaiter'.
			Transaction atomic: [ ref awaitAt: 1 put: #w ] ].
		self waitUntil: [ self isProcessNamed: 'toolRetryWaiter' waitingOn: #access ].
		handoff at: 1 put: w observation.
		self waitUntil: [ self isProcessNamed: 'toolRetryHolder' waitingOn: #future ].
		waiterPid := self pidOf: 'toolRetryWaiter'.
		holderPid := self pidOf: 'toolRetryHolder'.
		attempts := (self replyTo: '{"id": 1, "op": "diag.attempts", "args": {}}') at: 'result'.
		rows := ((self replyTo: '{"id": 2, "op": "diag.processes", "args": {}}') at: 'result') at: 'processes'.
		chains := (self replyTo: '{"id": 3, "op": "diag.waitChains", "args": {}}') at: 'result'.
		w cancel.
		w awaitOutcome.
		scope join ].
	self assert: #cancelled equals: (handoff at: 3).
	self assert: 0 equals: (ref at: 1).
	record := self attemptNamed: 'toolRetryWaiter' in: attempts.
	self assert: record notNil.
	self assert: waiterPid equals: (record at: 'pid').
	self assert: { 'retrying'. 'access'. 0. 0. 0 }
		equals: { record at: 'state'. record at: 'waitKind'. record at: 'reads'. record at: 'redo'. record at: 'undo' }.
	self assert: (record at: 'retries') >= 1.
	self assert: ((attempts at: 'byState') at: 'retrying') >= 1.
	row := rows detect: [ :each | (each at: 'pid') = waiterPid ].
	self assert: (row at: 'inTransaction').
	self assert: 'access' equals: (row at: 'waitKind').
	self deny: ((rows detect: [ :each | (each at: 'pid') = holderPid ]) at: 'inTransaction').
	edge := self edgeOfPid: waiterPid in: chains.
	self assert: edge notNil.
	self assert: { 'access'. true. holderPid }
		equals: { edge at: 'waitKind'. edge at: 'known'. edge at: 'targetPid' }.
	self assert: ((chains at: 'chains') anySatisfy: [ :chain |
		(chain at: 'cycle') and: [ (chain at: 'edges') anySatisfy: [ :edge | (edge at: 'pid') = waiterPid ] ] ])
]

{ #category : #support }
ToolSessionTest >> replyTo: aRequestString [
	"The one reply to aRequestString, over a fresh connection (a RecordingConnection closes once its queue runs out)."
	connection := RecordingConnection new.
	connection queue: aRequestString.
	^ self runSession at: 1
]

{ #category : #support }
ToolSessionTest >> entryNamed: aName in: anArray [
	^ anArray detect: [ :each | (each at: 'name') = aName ] ifNone: [ nil ]
]

{ #category : #support }
ToolSessionTest >> assertNamesAscending: anArray [
	2 to: anArray size do: [ :index |
		self assert: ((anArray at: index - 1) at: 'name') < ((anArray at: index) at: 'name') ]
]

{ #category : #tests }
ToolSessionTest >> testListsPackagesSortedByName [
	| result numbers |
	result := (self replyTo: '{"id": 1, "op": "code.packages", "args": {}}') at: 'result'.
	self assert: result size > 10.
	self assertNamesAscending: result.
	numbers := self entryNamed: 'Kernel-Numbers' in: result.
	self assert: numbers notNil.
	self assert: (numbers at: 'classes') >= 6.
	self assert: (self entryNamed: 'Web-Tools' in: result) notNil
]

{ #category : #tests }
ToolSessionTest >> testListsTheClassesOfAPackage [
	| result integer fraction |
	result := (self replyTo: '{"id": 1, "op": "code.classes", "args": {"package": "Kernel-Numbers"}}') at: 'result'.
	self assertNamesAscending: result.
	integer := self entryNamed: 'Integer' in: result.
	self assert: (integer at: 'superclass') equals: 'Number'.
	self assert: (integer at: 'kind') equals: 'abstract'.
	self assert: (integer at: 'category') equals: 'Kernel-Numbers'.
	fraction := self entryNamed: 'Fraction' in: result.
	self assert: (fraction at: 'kind') equals: 'value'.
	self assert: (self entryNamed: 'ToolSession' in: result) isNil
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownPackagesAndMissingArguments [
	| replies |
	connection queue: '{"id": 1, "op": "code.classes", "args": {"package": "Nope-Nothing"}}'.
	connection queue: '{"id": 2, "op": "code.classes", "args": {}}'.
	connection queue: '{"id": 3, "op": "code.class", "args": {"name": 7}}'.
	connection queue: '{"id": 4, "op": "code.protocols", "args": {"class": "Integer", "side": "both"}}'.
	connection queue: '{"id": 5, "op": "code.source", "args": {"class": "Integer", "side": "instance"}}'.
	replies := self runSession.
	self assert: replies size equals: 5.
	self assert: (((replies at: 1) at: 'error') at: 'tag') equals: 'notFound'.
	self assert: (((replies at: 2) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 3) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 4) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: (((replies at: 5) at: 'error') at: 'tag') equals: 'badRequest'.
	self assert: ((replies at: 5) at: 'id') equals: 5
]

{ #category : #tests }
ToolSessionTest >> testDescribesAValueClass [
	| result |
	result := (self replyTo: '{"id": 1, "op": "code.class", "args": {"name": "Fraction"}}') at: 'result'.
	self assert: (result at: 'name') equals: 'Fraction'.
	self assert: (result at: 'superclass') equals: 'Number'.
	self assert: (result at: 'package') equals: 'Kernel-Numbers'.
	self assert: (result at: 'kind') equals: 'value'.
	self assert: (result at: 'comment') size > 0.
	self assert: (result at: 'fields') equals: #('numerator' 'denominator').
	self assert: (result at: 'equalityKey') equals: #('numerator' 'denominator').
	self assert: (result at: 'domain') equals: 'numeric'.
	self assert: ((result at: 'definition') includesSubstring: '#name : #Fraction').
	self assert: ((result at: 'definition') includesSubstring: '#fields : [ #numerator, #denominator ]').
	self assert: ((result at: 'definition') includesSubstring: '#category : ''Kernel-Numbers''').
	self deny: (result includesKey: 'escapeSchema')
]

{ #category : #tests }
ToolSessionTest >> testDescribesAnExceptionClass [
	| result schema |
	result := (self replyTo: '{"id": 1, "op": "code.class", "args": {"name": "ZeroDivide"}}') at: 'result'.
	self assert: (result at: 'kind') equals: 'identity'.
	self assert: (result at: 'instanceVariableNames') equals: #('dividend').
	self assert: (result at: 'classVariableNames') equals: #().
	schema := result at: 'escapeSchema'.
	self assert: (schema at: 'tag') equals: 'ZeroDivide'.
	self assert: (schema at: 'delivery') equals: 'typed'.
	self assert: ((schema at: 'fields') at: 'dividend') equals: 'completedValue'.
	self assert: ((schema at: 'omissions') at: 'signalContext') equals: 'nil'.
	self assert: ((result at: 'definition') includesSubstring: '#escapeSchema : { #tag : #ZeroDivide, #delivery : #typed').
	self deny: (result includesKey: 'fields')
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownClasses [
	| reply |
	reply := self replyTo: '{"id": 9, "op": "code.class", "args": {"name": "NoSuchClassAnywhere"}}'.
	self assert: (reply at: 'id') equals: 9.
	self assert: ((reply at: 'error') at: 'tag') equals: 'notFound'.
	self assert: (((self replyTo: '{"id": 10, "op": "code.protocols", "args": {"class": "NoSuchClassAnywhere"}}') at: 'error') at: 'tag') equals: 'notFound'
]

{ #category : #tests }
ToolSessionTest >> testListsProtocolsWithSortedSelectors [
	| result arithmetic classSide |
	result := (self replyTo: '{"id": 1, "op": "code.protocols", "args": {"class": "Integer", "side": "instance"}}') at: 'result'.
	self assertNamesAscending: result.
	arithmetic := self entryNamed: 'arithmetic' in: result.
	self assert: ((arithmetic at: 'selectors') includes: '+').
	self assert: ((arithmetic at: 'selectors') includes: 'gcd:').
	self assert: ((arithmetic at: 'selectors') indexOf: '+') < ((arithmetic at: 'selectors') indexOf: 'gcd:').
	classSide := (self replyTo: '{"id": 2, "op": "code.protocols", "args": {"class": "TestCase", "side": "class"}}') at: 'result'.
	self assert: (((self entryNamed: 'running' in: classSide) at: 'selectors') includes: 'run')
]

{ #category : #tests }
ToolSessionTest >> testAnswersMethodSources [
	| var result pragmas |
	result := (self replyTo: '{"id": 1, "op": "code.source", "args": {"class": "Integer", "side": "instance", "selector": "+"}}') at: 'result'.
	self assert: ((result at: 'source') beginsWith: '+ aNumber').
	self assert: (result at: 'category') equals: 'arithmetic'.
	self assert: (result at: 'primitive') equals: 'integerArithmetic'.
	self assert: (result at: 'pragmas') equals: #().
	result := (self replyTo: '{"id": 2, "op": "code.source", "args": {"class": "ValueEqualityTest", "side": "instance", "selector": "testIdenticalFieldsUnequal"}}') at: 'result'.
	self assert: (result at: 'primitive') isNil.
	pragmas := result at: 'pragmas'.
	self assert: pragmas size equals: 1.
	self assert: ((pragmas at: 1) at: 'selector') equals: 'conforms:'.
	self assert: ((pragmas at: 1) at: 'arguments') equals: #('''F-34.3-047''').
	result := (self replyTo: '{"id": 3, "op": "code.source", "args": {"class": "TestCase", "side": "class", "selector": "run"}}') at: 'result'.
	self assert: ((result at: 'source') beginsWith: 'run')
]

{ #category : #tests }
ToolSessionTest >> testReportsUnknownSelectors [
	| reply |
	reply := self replyTo: '{"id": 4, "op": "code.source", "args": {"class": "Integer", "side": "instance", "selector": "noSuchSelector"}}'.
	self assert: ((reply at: 'error') at: 'tag') equals: 'notFound'.
	self assert: (((reply at: 'error') at: 'text') includesSubstring: 'Integer')
]

{ #category : #tests }
ToolSessionTest >> testShowsAFamilyAsATreeAndItsLocalGrantOnlyAsDiagnostics [
	"ADR-020 N.1, N.2, I.8 (section 31, section 4.16.7, section 20.12.1; F-34.3-091's protocol leg): the manager of a shared region lends the whole region, read-only delegable, to a fork, whose transaction lends it read-only to a collection's three members — a transaction-local grant held by the operation. While the owner is held after the first member's establishment, the second has completed and waits on #turn — under a speculation window (ADR-020 J.2) the first is held until the second has completed ahead of it, a candidate, and the third has run ahead too. diag.attempts answers the family as a tree: the owner's attempt at depth 0 with its family — three positions, the frontier at 1, one success, the window, one position not started under a window of 0 and none under a wider one, not doomed, the waiting members' pids —, the operation's transaction-local grant counted on it, and right after it the member at depth 1: its parent's pid, position 1, the head under a window of 0 and a candidate under a wider one, complete with a candidate success, parked on turn; the totals count one family and its complete members, and diag.processes marks the member. diag.grants lists the transaction-local lease with its transaction's age under transaction and the fork's ordinary lease with none; lifecycle.regions, asked by the manager, lists the ordinary grant only, and lifecycle.self the session's own name and priority: no member and no transaction-local grant under lifecycle."
	| window mode members shared script var description var attempts var grants var rows owner member family records leases local ordinary region lent |
	window := RuntimeDiagnostics speculationWindow.
	mode := window = 0 ifTrue: [ 'head' ] ifFalse: [ 'candidate' ].
	shared := SharedRegion create.
	shared allocateDuring: [ Array new: 2 ].
	script := ScheduleScript named: #toolSessionFamily.
	script checkpoint: #childEstablished for: 'toolFamilyOwner' occurrence: 1.
	script checkpoint: #toolFamilyLooked.
	script order: #toolFamilyLooked before: #childEstablished.
	window > 0 ifTrue: [
		script checkpoint: #toolC0Held for: 'toolC0' occurrence: 1.
		script checkpoint: #childCompleted for: 'toolC1' occurrence: 1.
		script order: #childCompleted before: #toolC0Held ].
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			scope
				fork: [ :authority | ToolSessionTest familyLendingFrom: authority leases first footprint ]
				under: (BorrowRequest exclusive: shared control wholeRegionFootprint delegation: #readOnly).
			self waitUntil: [ self isProcessNamed: 'toolC1' waitingOn: #turn ].
			window > 0 ifTrue: [ self waitUntil: [ self isProcessNamed: 'toolC2' waitingOn: #turn ] ].
			self waitUntil: [ self isProcessNamed: 'toolFamilyOwner' waitingOn: #checkpoint ].
			description := self regionsReplyKeeping: { shared }.
			attempts := (self replyTo: '{"id": 1, "op": "diag.attempts", "args": {}}') at: 'result'.
			grants := ((self replyTo: '{"id": 2, "op": "diag.grants", "args": {}}') at: 'result') at: 'leases'.
			rows := ((self replyTo: '{"id": 3, "op": "diag.processes", "args": {}}') at: 'result') at: 'processes'.
			Checkpoint reach: #toolFamilyLooked.
			scope join ] ].
	owner := self attemptNamed: 'toolFamilyOwner' in: attempts.
	member := self attemptNamed: 'toolC1' in: attempts.
	self assert: owner notNil.
	self assert: member notNil.
	records := attempts at: 'attempts'.
	self assert: ((records collect: [ :each | each at: 'pid' ]) indexOf: (member at: 'pid'))
		equals: ((records collect: [ :each | each at: 'pid' ]) indexOf: (owner at: 'pid')) + 1.
	self assert: { 0. 1 } equals: { owner at: 'depth'. member at: 'depth' }.
	family := owner at: 'family'.
	members := window = 0 ifTrue: [ 1 ] ifFalse: [ 2 ].
	self assert: { owner at: 'pid'. 3. 1. 1. 0. 0. 0. 0. window. 2 - members. false }
		equals: (ToolSession familyFieldNames collect: [ :key | family at: key ]).
	self assert: members equals: (family at: 'members') size.
	self assert: (member at: 'pid') equals: (family at: 'members') first.
	self assert: { 1. nil. nil } equals: { owner at: 'grants'. owner at: 'parent'. owner at: 'member' }.
	self assert: { owner at: 'pid'. 1. mode. 'complete'. 'succeeded'. 0. 0. nil }
		equals: { member at: 'parent'. member at: 'position'. member at: 'mode'. member at: 'member'. member at: 'outcome'. member at: 'reexecutions'. member at: 'grants'. member at: 'family' }.
	self assert: { 'parked'. 'turn' } equals: { member at: 'state'. member at: 'waitKind' }.
	self assert: { 1. members } equals: { attempts at: 'families'. attempts at: 'members' }.
	self assert: members equals: ((attempts at: 'byMember') at: 'complete').
	self assert: ((rows detect: [ :each | (each at: 'name') = 'toolC1' ]) at: 'inTransaction').
	leases := grants at: 'records'.
	local := leases select: [ :each | (each at: 'class') = 'transactionLocal' ].
	ordinary := leases select: [ :each | (each at: 'class') = 'ordinary' and: [ (each at: 'holderPid') = (owner at: 'pid') ] ].
	self assert: 1 equals: local size.
	self assert: (owner at: 'pid') equals: (local first at: 'holderPid').
	self assert: (local first at: 'transaction') isInteger.
	self assert: 1 equals: ordinary size.
	self assert: nil equals: (ordinary first at: 'transaction').
	region := (description at: 'regions') first.
	self assert: 1 equals: (region at: 'grants') size.
	lent := (region at: 'grants') first.
	self assert: #('footprintKind' 'holderPid' 'mode' 'state') equals: (self keysOf: lent).
	self assert: (owner at: 'pid') equals: (lent at: 'holderPid').
	self assert: #('name' 'priority') equals: (self keysOf: ((self replyTo: '{"id": 4, "op": "lifecycle.self", "args": {}}') at: 'result'))
]

{ #category : #tests }
ToolSessionTest >> testOrdersTheAttemptsAsTheirFamiliesTree [
	"ADR-020 N.2 (treeOf:, describeAttempt:): records in the snapshot's order — an outer attempt with a family, its two members, the second of which is the parent of a nested family with one member, listed last, an unrelated outer attempt and a member whose parent is not listed — come as a tree: each record whose parent is not listed, followed by its family's members in position order, depth first, with their depths; each family entry names its listed members' pids, read under familyFieldNames."
	| session family nested records ordered |
	session := ToolSession on: connection.
	family := { 10. 2. 0. 0. 0. 0. 0. 0. 0. 0. false }.
	nested := { 21. 1. 0. 0. 0. 0. 0. 0. 0. 0. false }.
	records := {
		{ 10. 'outer'. 0. #parked. #scope. 0. 0. 0. 0. 0. nil. nil. nil. nil. nil. nil. family }.
		{ 15. 'other'. 0. #running. nil. 0. 0. 0. 0. 0. nil. nil. nil. nil. nil. nil. nil }.
		{ 21. 'second'. 0. #parked. #scope. 0. 0. 0. 0. 0. 10. 1. #head. #running. nil. 0. nested }.
		{ 20. 'first'. 0. #parked. #turn. 1. 0. 0. 0. 0. 10. 0. #head. #complete. #failed. 0. nil }.
		{ 30. 'stray'. 0. #parked. #turn. 0. 0. 0. 0. 0. 99. 3. #candidate. #complete. #succeeded. 1. nil }.
		{ 31. 'nested'. 0. #parked. #checkpoint. 0. 0. 0. 0. 1. 21. 0. #head. #running. nil. 0. nil } }
		collect: [ :each | session describeAttempt: each ].
	ordered := session treeOf: records.
	self assert: #('outer' 'first' 'second' 'nested' 'other' 'stray') equals: (ordered collect: [ :each | each at: 'name' ]).
	self assert: #(0 1 1 2 0 0) equals: (ordered collect: [ :each | each at: 'depth' ]).
	self assert: #(20 21) equals: (((ordered at: 1) at: 'family') at: 'members').
	self assert: #(31) equals: (((ordered at: 3) at: 'family') at: 'members').
	self assert: 10 equals: (((ordered at: 1) at: 'family') at: 'owner').
	self assert: false equals: (((ordered at: 1) at: 'family') at: 'doomed').
	self assert: 'failed' equals: ((ordered at: 2) at: 'outcome').
	self assert: 'candidate' equals: ((ordered at: 6) at: 'mode')
]
