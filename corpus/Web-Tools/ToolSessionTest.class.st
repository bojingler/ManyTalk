"The tool protocol over a RecordingConnection: evaluation replies, error replies, unknown operations, malformed requests, the transcript fan-out of ADR-017 J (the session subscribes its own SharedQueue with the Transcript service; Transcript flush waits until the service handled what was written before), the read-only browsing operations code.packages, code.classes, code.class, code.protocols and code.source (happy path and notFound for each), lifecycle.self, the diagnostics diag.processes, diag.actors and diag.waitChains (a turn of ToolSessionActorFixture waiting on a future is a known edge), the region and lease inspector of ADR-018 K (lifecycle.regions over the regions the session's evaluations answered, kept up to a bound; diag.grants listing this process's live task scopes with their owner, bounded, beside the lease diagnostics and the structured ledger counts; diagnostic records read generically, unknown elements included), the shared regions of ADR-019 J.9 under it (a SharedRegion the session's task created, kept beside an OwnedRegion with its kind and described as its manager sees it — registrations, and the grant while a scope's child borrows a subregion —; one another process created, described only as any holder may know it; the bound shared by both kinds; nothing of a transaction held over a shared region's objects under lifecycle.regions; diag.grants listing a read-only lease over a shared region's range with its holder), the provisional-attempts view of ADR-019 N (diag.attempts listing an attempt held at a checkpoint inside its body with the eight fields of RuntimeDiagnostics attempts, diag.processes marking its process inTransaction, the bound with the oldest transaction first, nothing of it under lifecycle.*), the #access edges of ADR-019 I.4 as diag.waitChains answers them (a task waiting in awaitAt:put: under a child's read-only borrow, and a transaction waiting at its retry point, each a known edge to the borrower, the cycle the borrower closes by waiting for the waiter answered first), the closed-child families of ADR-020 N (diag.attempts answering a family as a tree — the owner's attempt with its family entry and its operation's transaction-local grant counted, a member waiting on turn with its candidate success right after it, one level deeper, marked in diag.processes —, the grant under diag.grants with its transaction's age and never under lifecycle.regions or lifecycle.self; the tree order and the family entries of synthetic records; a lease record's seventh element named transaction), server.stop (#stop sent to the listener's reference, here the fixture's; unavailable without one), server.cancelConnection (the pid asked of the listener's reference, the fixture's; refused for the session's own process, without a pid, without a listener, and for a pid no connection has; slice WS-E8.4), diag.collections (RuntimeDiagnostics collections under its names), the lease records' region (regionKind and regionId named), the logical stack of a failed evaluation (its frames' shape, the block frames marked, the session's own frames cut off), and the editing half of the browser for methods (ADR-021 D.1, D.2, C.2, C.7; slice WS-E8.1): code.save's reply and the installed method, a compile error with its line and column, a stale save refused and the deliberate overwrite, a protected selector of a value class refused (ToolSessionValueFixture), a save and a removal refused inside a transaction, code.removeMethod with notFound, code.subscribe with the code.changed events another session's save, replacement and removal publish, and code.export of a class, a package and a package's extension file — the generated initializeDeclaredBindings left out and #type rendered since slice WS-E8.4 —, and under a sources writer (manytalk serve --sources-dir, slice WS-E8.4) the files a save and a removal rewrite named under written and a file the host refuses reported as a warning, the image keeping the change — every change under a selector of its own on ToolSessionEditFixture, removed again —, and the inspector (ADR-021 D.3; slice WS-E8.3): eval.evaluate's object handle for a value with state only, inspect.object of a value with its descriptor and of an identity object with the navigation through its fields' handles, the four kinds, inspect.id on request only and refused for a value, inspect.release with notFound afterwards and badRequest, the table's bound with handles never reused, another principal's object — the retained alias of a unit a keeper actor of ToolSessionInspectFixture took — notReadable with OwnershipError and a lent object notReadable with AccessSuspended while its borrow lasts, a shared region's object readable, retired for the instances of a value class whose name was rebound to a new version, and diag.owner's record as a diagnostic; and the editing half of the browser for classes and packages (ADR-021 D.1, D.2, D.6, C.3–C.7; slice WS-E8.2): code.classify's dry run of every kind with its properties (no change, ordinary, descriptor-changing with a new version possible, a rename refused) and its compileFailed, notFound and badRequest; code.definePackage with the package listed at once without a class; code.defineClass of a value class with its methods, of a header change in place (classChanged, noChange, and refused with its classification), of a new version with the retired one listed by code.classes, reached by its identityHash, read-only, and its instances marked retired by inspect.object with their own descriptor; a new version and a removal of a class with subclasses refused naming them; every refusal before effect (a kernel package, an unknown package or superclass, methods that do not compile, a protected selector, an Extension header, a header that does not read, a new version of an unbound name, a kernel class's removal, the badRequests); code.removeClass leaving the class listed retired; code.removePackage refused while a class is bound, then the package listed no more; the sources writer's files after every class and package change; code.save's boundary-capture warnings; the generated initializeDeclaredBindings answered derived and refused to save and remove; and the class and package kinds of code.changed in order — each test under fresh names in a package of its own, defined at run time. Since slice WS-E9.0 (the administrator's decision D42) durable sessions: a session made durable as manytalk serve makes one (serveAs:token:queue:control:, durableSessionOn:) with its own evaluator actor, driven slice by slice (serveSlice) over RecordingConnections kept open, the test playing the listener — handing it connections and cancels through its request queue (hand:to:as:), answering connectionFor: — and holding evaluations at checkpoints: a request answered while the evaluation runs, the connection's first frame session.attached, the evaluation's pid recorded and listed by server.evaluations as the session's own; a reload — the connection ended, a newer one handed over — reattaching with the evaluation running, its outcome pushed as eval.completed with its purpose and the inspector's handle still answered; the grace period, extended while the evaluation runs and starting again after it, the session then retiring and refusing a connection handed over late; a takeover, the older connection told session.takenOver and closed; the session's own evaluation cancelled through server.cancelEvaluation, answering evaluationCancelled, while the session, the inspector's other objects and the evaluator go on; and another session's evaluation cancelled through the listener (the fixture standing in for it), the session the listener hands the cancel cancelling its own. Since slice WS-E9.1 (ADR-022 J row 7) the method menu's operations: code.implementors paged, with its rows' package and protocol, a class-side implementor and a selector nothing defines, its refusals; the answer exact after methods installed and removed through the manager, entered in place, and behind its back, found by the next query's walk; code.senders through a block's literals, a Symbol inside a literal Array left out; the special and the inlined selectors named, the inline forms checked against the in-image compiler, and both operations refused inside a transaction. Since slice WS-E9.2 (ADR-022 J row 9, the administrator's decision D43) the 0.1.x cuts and the Workers column: diag.workers answering counts only, which sum over the pools; diag.processes counting the workers of a future whose parallelCollect: has three spinning members — this test's process one worker of its own, the waiting collector each running member, each running member listed with its name and steps under the parallel executor, none counted under the reference executor —; lifecycle.actors listing the actors evaluations answered (an ActorControl, kept with its reference, and an ActorReference handed over) and lifecycle.closeActor closing the idle one, terminated at once, refusing the reference-only one, an unknown and a missing ref; a busy actor, its turn waiting on a held future, closed — closing or terminated, then terminated once the turn settled —, its init turn held at its end until that message is queued, the row naming the init turn meanwhile and the message's turn once nothing is queued (slice WS-K16); a durable session's lifecycle.actors answered by the front process while an evaluation runs, its evaluator with that evaluation's turn's pid, the listener, and an actor an earlier evaluation spawned listed and not closable (OwnershipError); and inspect.elements' pages over 300 elements, an element with state with a handle, a protocol object's none, the badRequests and notFound; and restricted Level 0 in the tools (ADR-022 N.1, N.3): diag.levelZero answering RuntimeDiagnostics levelZero under its fifteen names (twenty-nine since slice M9.0: the chain's counts, ADR-028 R.1), the mode as levelZeroMode answers it and counts only, and diag.attempts reading a speculative attempt's record — slice WS-L1.2's four elements past a transaction's seventeen — beside a transaction's, counted apart; and the browser's pane menus (slice WS-E10.1): code.findClass's matches — exact, prefix, capitals (OC, OrdCol and Coll find OrderedCollection), substring, in that order —, its limit, its empty pattern and a removed class not found; code.references over a fresh class named from a method's frame, a block and the class side and by another class, a Symbol of its name no reference, paged, exact after a removal, notFound once the class is removed and no method names it (while one does, since slice WS-K43, answered under retired); code.removeProtocol under --sources-dir, the file named once, and its refusals before any removal — stale, inside a transaction, the generated method's protocol, a retired version —; code.classes' superclassPackage. The evaluation tests are the first-light tests of M1: they need the compiler bridge. The children and tasks of the transaction and access tests report through SharedStorage cells and capture no test case, which is process-owned. Since slice WS-E10.2 the System reporter: diag.system's one reply with every section and the two tunables, system.collectGarbage's pause and heap before and after, plain and compacting, and system.set changing the copy threads (refused under the reference executor with a Level 0 form) and the compaction setting, each set back, with its badRequests. The evaluation tests are the first-light tests of M1: they need the compiler bridge. The children and tasks of the transaction and access tests report through SharedStorage cells and capture no test case, which is process-owned. Since slice WS-K43 (ADR-021 C.5, C.6) a class whose class side overrides name is defined, listed, described, exported, edited, written to its file and removed by its defined name, with the warning, and code.references answers apart the methods that hold a removed class's binding — after the removal, after a definition of the name again, whose reply warns, and after a new version, which rebinds in place —, code.removeClass counting them, a method saved again moving to the bound ones; since the slice's review a class whose class side overrides isClass, isMeta, class, instanceSide, package (without a project and under one), comment or category is edited by its own state the same way, with the warning. Since slice WS-E11 the System view's pressure counters: diag.system's triggers and pauses (the collections by what asked for them and by their pause, each summing to the count, a requested collection counted), idleTrigger, transactions (a commit counted) and jit (its exits as records where merged), and diag.collections' sixteen names. Since slice WS-LIM a cancelled evaluation whose cleanup never ends, or ends at about the moment the session gives it up, and a tab's test run beside such tests (LastingCleanupFixture). Since slice WS-RG an evaluation, and a printString (ToolSessionRegionFixture), that fail inside allocateDuring: with a region that admits no allocation, answered with their own failures."
Class {
	#name : #ToolSessionTest,
	#superclass : #TestCase,
	#instVars : [ 'connection', 'handles', 'recorder' ],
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
	"A recording connection; the change journal's recorder the test finds, which a test that installs its own puts back."
	connection := RecordingConnection new.
	recorder := ChangeJournal recorder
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
ToolSessionTest >> testReportsAFailureInsideARefusingRegion [
	"Section 4.12.2: an evaluation that fails inside allocateDuring: with a region it sealed or handed over is answered with its own failure — text, stack and warnings —, though the session's handler runs under that selection; the refusal itself is answered as such, and the next evaluation runs as ever."
	| sealed handedOver replies |
	sealed := '| region | region := OwnedRegion create. region allocateDuring: [ TransferUnit define: region. '.
	handedOver := '| region arguments receiver | receiver := (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: ''receiver''; arguments: (SharedStorage size: 8 initial: 0) ])) reference. arguments := Array new: 1. region := OwnedRegion create. region allocateDuring: [ | root | root := Array with: 1. arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)). receiver send: #receive: withArguments: arguments. '.
	{ sealed , 'nil foo ]'.
	  sealed , '#(1 2) at: 7 ]'.
	  '| region var n | n := 1. region := OwnedRegion create. region allocateDuring: [ TransferUnit define: region. [ n + 1 ] future value ]'.
	  sealed , 'Array new: 3 ]'.
	  handedOver , '#(1 2) at: 7 ]'.
	  '3 + 4' } withIndexDo: [ :source :id |
		connection queue: (Json render: (Dictionary new
			at: 'id' put: id;
			at: 'op' put: 'eval.evaluate';
			at: 'args' put: (Dictionary new at: 'source' put: source; yourself);
			yourself)) ].
	replies := self runSession.
	self assert: 6 equals: replies size.
	#('Message not understood: foo' 'subscript out of bounds: 7' 'the var cell n' 'RegionSealed: ' 'subscript out of bounds: 7')
		withIndexDo: [ :text :id | | error |
			error := (replies at: id) at: 'error'.
			self assert: 'evaluationFailed' equals: (error at: 'tag').
			self assert: ((error at: 'text') includesSubstring: text).
			self assert: ((error at: 'stack') anySatisfy: [ :frame | (frame at: 'selector') = 'allocateDuring:' ]) ].
	self assert: 1 equals: (((replies at: 3) at: 'error') at: 'warnings') size.
	self assert: '7' equals: (((replies at: 6) at: 'result') at: 'printString')
]

{ #category : #tests }
ToolSessionTest >> testAFailuresTextIsMadeUnderASelectionThatAdmitsAllocations [
	"Section 4.12.2: an evaluation fails inside allocateDuring: with a region that admits allocations, and its error's messageText prints an object of the region that keeps what it made (CachingPrintFixture, CachingTextErrorFixture): the text is made under the evaluation's selection, so a later evaluation can send the region with that object to an actor. The holder that carries the region between the evaluations prints neither."
	| session holder error result |
	session := ToolSession on: connection.
	holder := ((self ask: session op: 'eval.evaluate' args: (self args: { 'source'. '| region | region := OwnedRegion create. ToolSessionInspectFixture holding: { region. region allocateDuring: [ CachingPrintFixture new ] }' })) at: 'result') at: 'object'.
	error := (self ask: session op: 'eval.evaluate' args: (self args: { 'source'. '[ :holder | holder held first allocateDuring: [ (CachingTextErrorFixture new printed: holder held last; yourself) signal ] ]'. 'arguments'. { holder } })) at: 'error'.
	self assert: 'evaluationFailed' equals: (error at: 'tag').
	self assert: ((error at: 'text') includesSubstring: 'failed with a caching object').
	result := self ask: session op: 'eval.evaluate' args: (self args: { 'source'. '[ :holder | | receiver | receiver := (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec | spec name: ''receiver''; arguments: (SharedStorage size: 8 initial: 0) ])) reference. receiver send: #receive: with: (TransferArgument root: holder held last unit: (TransferUnit define: holder held first)). #sent ]'. 'arguments'. { holder } }).
	self deny: (result includesKey: 'error').
	self assert: '#sent' equals: ((result at: 'result') at: 'printString')
]

{ #category : #tests }
ToolSessionTest >> testAPrintStringThatFailsInsideARefusingRegionNamesItsError [
	"The inspector shows an object whose printOn: fails, with the error's text (printStringOf:), when printOn: fails under a selection that refuses the handler's allocations."
	self
		assert: '<printString failed: subscript out of bounds: 7>'
		equals: ((ToolSession on: connection) printStringOf: ToolSessionRegionFixture new)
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
	"ADR-021 D.1, D.3, D.5, D.7 (slice M7.0): every operation name M7's slices build answered
	unavailable, not unknownOperation, until its slice landed — the five WS-E8.1 built, the five
	of the inspector WS-E8.3 built, the two WS-E8.4 built and the five of class and package
	editing WS-E8.2 built —; and slice WS-E9.2 (ADR-022 J row 9) shipped the owner's cuts to 0.1.x
	(D37, question 6): inspect.elements, the last unavailable name, and diag.workers,
	lifecycle.actors and lifecycle.closeActor, which were unknown until then. None is unavailable
	or unknown now."
	self assert: #() asArray equals: ToolSession unavailableOperations asArray.
	#('inspect.elements' 'diag.workers' 'lifecycle.actors' 'lifecycle.closeActor') doWithIndex: [ :op :i |
		| reply tag |
		reply := self replyTo: '{"id": ', i printString, ', "op": "', op, '", "args": {}}'.
		self assert: (reply at: 'id') equals: i.
		tag := (reply at: 'error' ifAbsent: [ Dictionary new ]) at: 'tag' ifAbsent: [ nil ].
		self deny: tag = 'unavailable'.
		self deny: tag = 'unknownOperation' ]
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
	"diag.processes answers what RuntimeDiagnostics answers, as the page expects it: one row per process with the eight keys, a running process outside any transaction in the default pool (this test's own; inTransaction, ADR-019 N), and the ten ledger counts under their names (section 31; ADR-011 H.10). Under the parallel executor diag.processes lists every worker's processes, so a running process in a transaction may belong to another test running at once (a save or an attempt test); the test selects a running process that is not in one — its own is such — rather than the first running row, which the transactional case of testListsProvisionalAttemptsAsDiagnostics covers."
	| result rows mine ledger |
	result := (self replyTo: '{"id": 1, "op": "diag.processes", "args": {}}') at: 'result'.
	rows := result at: 'processes'.
	self assert: rows size >= 1.
	mine := rows detect: [ :each | (each at: 'state') = 'running' and: [ (each at: 'inTransaction') not ] ] ifNone: [ nil ].
	self assert: mine notNil.
	self assert: (mine at: 'pid') > 0.
	self assert: (mine at: 'steps') > 0.
	self assert: (mine at: 'waitKind') isNil.
	self assert: (mine at: 'band') isInteger.
	self assert: 'default' equals: (mine at: 'pool').
	self assert: (mine includesKey: 'name').
	self assert: false equals: (mine at: 'inTransaction').
	"Since slice WS-Y4 two more keys, localWords and localFreezes (ADR-037; null without manytalk --low-latency)."
	self assert: 12 equals: mine size.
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
	self assert: #() asArray equals: (region at: 'grants').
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
	self assert: #('grants' 'id' 'kind' 'managed' 'registrations' 'sealed') asArray equals: (self keysOf: shared).
	self assert: #('grants' 'id' 'kind' 'owner' 'registrations' 'sealed') asArray equals: (self keysOf: owned).
	self assert: 'shared' equals: (shared at: 'kind').
	self assert: 'owned' equals: (owned at: 'kind').
	self assert: (shared at: 'managed').
	self deny: (shared at: 'sealed').
	sharedId := session keptRegions last descriptor regionId.
	self assert: sharedId equals: (shared at: 'id').
	self deny: (owned at: 'id') = sharedId.
	self assert: #() asArray equals: (shared at: 'grants').
	registrations := shared at: 'registrations'.
	self assert: #('range' 'subregion') asArray equals: (registrations collect: [ :each | each at: 'kind' ]) sorted.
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
	self assert: #('footprintKind' 'holderPid' 'mode' 'state') asArray equals: (self keysOf: grant).
	self assert: { 'exclusive'. 'subregion'. holderPid. 'active' }
		equals: { grant at: 'mode'. grant at: 'footprintKind'. grant at: 'holderPid'. grant at: 'state' }.
	self assert: #() asArray equals: (((lending at: 'regions') last) at: 'grants').
	after := (session regionsDescription at: 'regions') first.
	self assert: #() asArray equals: (after at: 'grants').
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
	self assert: #('grants' 'id' 'kind' 'managed' 'registrations' 'sealed') asArray equals: (self keysOf: region).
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
		attempts := self resultOf: 'diag.attempts' until: [ :result |
			(self attemptNamed: 'toolSharedAttempt' in: result) notNil ].
		Checkpoint reach: #toolSharedAttemptLooked.
		self assert: #held equals: holder value ].
	self assert: 1 equals: (description at: 'kept').
	region := (description at: 'regions') first.
	self assert: #('grants' 'id' 'kind' 'managed' 'registrations' 'sealed') asArray equals: (self keysOf: region).
	self assert: (region at: 'managed').
	self assert: #() asArray equals: (region at: 'grants').
	self assert: 1 equals: (region at: 'registrations') size.
	self assert: (self attemptNamed: 'toolSharedAttempt' in: attempts) notNil.
	self assert: #tentative equals: ((box at: 1) at: 1)
]

{ #category : #tests }
ToolSessionTest >> testListsAGrantOverASharedRegionAsDiagnostics [
	"diag.grants lists a grant over a shared region among the rest, read generically as every lease (ADR-019 N, J.9; ADR-018 K): while a scope's child — held at a checkpoint — borrows a registered range of a shared region's object read-only, its lease is listed with its kind, class, state, holder (pid and name), depth and coverage, the holder pid the one SharedRegion >> grants names to the manager, and since slice WS-E8.4 (ADR-021 D.7) the region it covers — regionKind shared, regionId the id the manager's control names, the id lifecycle.regions shows —; once the scope has joined, no lease of that holder is left."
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
			diagnostics := self resultOf: 'diag.grants' until: [ :result |
				((result at: 'leases') at: 'records') anySatisfy: [ :each | (each at: 'holderName') = 'toolSharedReader' ] ].
			Checkpoint reach: #toolSharedLeaseLooked.
			scope join ] ].
	self assert: 1 equals: managerView size.
	grant := managerView first.
	record := ((diagnostics at: 'leases') at: 'records') detect: [ :each | (each at: 'holderName') = 'toolSharedReader' ] ifNone: [ nil ].
	self assert: record notNil.
	self assert: { 'readOnly'. 'ordinary'. 'active'. grant at: 3. 0. 'range' }
		equals: { record at: 'kind'. record at: 'class'. record at: 'state'. record at: 'holderPid'. record at: 'depth'. record at: 'coverage' }.
	self assert: { 'shared'. shared control descriptor regionId } equals: { record at: 'regionKind'. record at: 'regionId' }.
	self deny: (record includesKey: 'field8').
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
	#('regions' 'leases' 'leasesCapacity' 'scopes' 'aggregatesCapacity' 'temporaryFootprints' 'offerChannels' 'offers') do: [ :key |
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
	"Diagnostic records are read generically (ADR-018 K; WS-A8's allocation leases and any later field): an element beyond the known names appears under field<n> (a lease record's seventh is named transaction since WS-E7.1, ADR-020 I.8, its eighth and ninth regionKind and regionId since WS-E8.4, ADR-021 D.7), a Symbol as its String, an Array element by element, and a value that is no nil, Boolean, number, String or Array of those as its class name only, never its printString (section 31.1)."
	| session secret record |
	session := ToolSession on: connection.
	secret := OrderedCollection new.
	secret add: 'contents'.
	record := session
		describeRecord: { #allocation. #ordinary. #active. 7. 0. #fresh. 4096. #process. 31. #(#a 1). secret }
		named: ToolSession leaseFieldNames.
	self assert: 11 equals: record size.
	self assert: 'allocation' equals: (record at: 'kind').
	self assert: 7 equals: (record at: 'holderPid').
	self assert: 'fresh' equals: (record at: 'coverage').
	self assert: 4096 equals: (record at: 'transaction').
	self assert: 'process' equals: (record at: 'regionKind').
	self assert: 31 equals: (record at: 'regionId').
	self assert: #('a' 1) asArray equals: (record at: 'field10').
	self assert: '<OrderedCollection>' equals: (record at: 'field11').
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
	"The pid of the live process named aString; a parked process's row names it (a running one's record is out of its slot under the parallel executor), so the look is repeated until it does: a parked process may be awake for nothing during one (ADR-011 B.2)."
	| var row |
	self waitUntil: [ (row := RuntimeDiagnostics processes detect: [ :each | (each at: 2) = aString ] ifNone: [ nil ]) notNil ].
	^ row at: 1
]

{ #category : #support }
ToolSessionTest >> resultOf: anOperation until: aBlock [
	"The result of the diagnostics operation anOperation, without arguments, from the first answer of which aBlock answers true: a parked process may be awake for nothing during one look (ADR-011 B.2), and its row then carries neither its name nor its wait, or not that it runs a transaction."
	| var result |
	self waitUntil: [
		result := (self replyTo: '{"id": 1, "op": "' , anOperation , '", "args": {}}') at: 'result'.
		aBlock value: result ].
	^ result
]

{ #category : #support }
ToolSessionTest >> isAttemptNamed: aString waitingOn: aKind in: aResult [
	"Whether the diag.attempts result aResult lists the process named aString waiting on aKind."
	| record |
	record := self attemptNamed: aString in: aResult.
	^ record notNil and: [ (record at: 'waitKind') = aKind ]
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
	"diag.attempts (ADR-019 N; section 31, section 4.16.7: provisional transactional state shown only as diagnostics): an attempt held at a checkpoint inside its body — TransactionTest's held attempt: two writes to an owned Array, a read of one cell and a write of another — is listed with the keys of RuntimeDiagnostics attempts and its depth in the tree (ADR-020 N.1, N.2): its pid and process name, no retry, parked on a checkpoint, two reads (the cell, and the state of the grants over the storage it wrote), one buffered write and two undo entries, no transaction-local grant, no layer, no member part and no family, depth 0; the totals count it by state, no family and no member, and diag.processes marks its process inTransaction and no other. Once it has committed it is neither listed nor marked."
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
		result := self resultOf: 'diag.attempts' until: [ :reply |
			self isAttemptNamed: 'toolHeld' waitingOn: 'checkpoint' in: reply ].
		rows := (self resultOf: 'diag.processes' until: [ :reply |
			(reply at: 'processes') anySatisfy: [ :each | (each at: 'name') = 'toolHeld' and: [ each at: 'inTransaction' ] ] ]) at: 'processes'.
		Checkpoint reach: #toolLooked.
		self assert: #held equals: holder value ].
	self assert: 1 equals: (result at: 'total').
	self assert: 1 equals: ((result at: 'byState') at: 'parked').
	self assert: 0 equals: (result at: 'retries').
	self assert: 1 equals: (result at: 'attempts') size.
	record := self attemptNamed: 'toolHeld' in: result.
	self assert: record notNil.
	self assert: 18 equals: record size.
	self assert: { 0. 'parked'. 'checkpoint'. 2. 1. 2 }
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
		"Repeated until both show as parked: one may be awake for nothing during a look (ADR-011 B.2)."
		self waitUntil: [
			limited := (self replyTo: '{"id": 1, "op": "diag.attempts", "args": {"limit": 1}}') at: 'result'.
			((limited at: 'byState') at: 'parked' ifAbsent: [ 0 ]) = 2 ].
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
	self assert: #('name' 'priority') asArray equals: ((replies at: 1) at: 'result') keys sorted asArray.
	self assert: #('kept' 'limit' 'regions') asArray equals: ((replies at: 2) at: 'result') keys sorted asArray.
	self assert: #() asArray equals: (((replies at: 2) at: 'result') at: 'regions').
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
		attempts := self resultOf: 'diag.attempts' until: [ :result |
			self isAttemptNamed: 'toolRetryWaiter' waitingOn: 'access' in: result ].
		rows := (self resultOf: 'diag.processes' until: [ :result |
			#('toolRetryWaiter' 'toolRetryHolder') allSatisfy: [ :name |
				(result at: 'processes') anySatisfy: [ :each |
					(each at: 'name') = name and: [ (each at: 'waitKind') notNil
						and: [ (each at: 'inTransaction') = (name = 'toolRetryWaiter') ] ] ] ] ]) at: 'processes'.
		chains := self resultOf: 'diag.waitChains' until: [ :result |
			(result at: 'chains') anySatisfy: [ :chain |
				(chain at: 'cycle') and: [ (chain at: 'edges') anySatisfy: [ :edge | (edge at: 'pid') = waiterPid ] ] ] ].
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
	self assert: (result at: 'fields') equals: #('numerator' 'denominator') asArray.
	self assert: (result at: 'equalityKey') equals: #('numerator' 'denominator') asArray.
	self assert: (result at: 'domain') equals: 'numeric'.
	self assert: ((result at: 'definition') includesSubstring: '#name : #Fraction').
	self assert: ((result at: 'definition') includesSubstring: '#fields : [ #numerator, #denominator ]').
	self assert: ((result at: 'definition') includesSubstring: '#category : ''Kernel-Numbers''').
	self deny: (result includesKey: 'escapeSchema')
]

{ #category : #tests }
ToolSessionTest >> testDescribesAValueClassThatInheritsFields [
	"Section 1.7.1: code.class's fields, equalityKey and constraints are the descriptor's, over every representation field; the header shows the fields the class declares, a key only where it is not the default, and no constraint of an inherited field; saved as it stands, it is no change."
	| session package upper lower header var result |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	upper := (self freshName: 'VkUpper') asString.
	lower := (self freshName: 'VkLower') asString.
	self define: (self header: upper keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #x ], #constraints : { #x : #number }') in: package through: session.
	self define: (self header: lower keys: ', #superclass : #' , upper , ', #kind : #value, #fields : [ #y ]') in: package through: session.
	result := (self ask: session op: 'code.class' args: (self args: { 'name'. lower })) at: 'result'.
	self assert: { #('x' 'y') asArray. #('x' 'y') asArray. #('y') asArray } equals: { (result at: 'fields') asArray. (result at: 'equalityKey') asArray. (result at: 'instanceVariableNames') asArray }.
	self assert: 'number' equals: ((result at: 'constraints') at: 'x').
	header := result at: 'definition'.
	self assert: (header includesSubstring: '#fields : [ #y ]').
	self deny: (header includesSubstring: '#equalityKey').
	self deny: (header includesSubstring: '#constraints').
	result := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. header })) at: 'result'.
	self assert: 'noChange' equals: (result at: 'change')
]

{ #category : #tests }
ToolSessionTest >> testDescribesAnExceptionClass [
	| result schema |
	result := (self replyTo: '{"id": 1, "op": "code.class", "args": {"name": "ZeroDivide"}}') at: 'result'.
	self assert: (result at: 'kind') equals: 'identity'.
	self assert: (result at: 'instanceVariableNames') equals: #('dividend') asArray.
	self assert: (result at: 'classVariableNames') equals: #() asArray.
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
	self assert: (result at: 'pragmas') equals: #() asArray.
	self assert: (result at: 'epoch') isInteger.
	self assert: (result at: 'epoch') <= RuntimeDiagnostics codeModificationEpoch.
	result := (self replyTo: '{"id": 2, "op": "code.source", "args": {"class": "ValueEqualityTest", "side": "instance", "selector": "testIdenticalFieldsUnequal"}}') at: 'result'.
	self assert: (result at: 'primitive') isNil.
	pragmas := result at: 'pragmas'.
	self assert: pragmas size equals: 1.
	self assert: ((pragmas at: 1) at: 'selector') equals: 'conforms:'.
	self assert: ((pragmas at: 1) at: 'arguments') equals: #('''F-34.3-047''') asArray.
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
			attempts := self resultOf: 'diag.attempts' until: [ :result |
				(self isAttemptNamed: 'toolFamilyOwner' waitingOn: 'checkpoint' in: result)
					and: [ (self isAttemptNamed: 'toolC1' waitingOn: 'turn' in: result)
					and: [ window = 0 or: [ self isAttemptNamed: 'toolC2' waitingOn: 'turn' in: result ] ] ] ].
			grants := ((self replyTo: '{"id": 2, "op": "diag.grants", "args": {}}') at: 'result') at: 'leases'.
			rows := (self resultOf: 'diag.processes' until: [ :result |
				(result at: 'processes') anySatisfy: [ :each | (each at: 'name') = 'toolC1' and: [ each at: 'inTransaction' ] ] ]) at: 'processes'.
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
	self assert: #('footprintKind' 'holderPid' 'mode' 'state') asArray equals: (self keysOf: lent).
	self assert: (owner at: 'pid') equals: (lent at: 'holderPid').
	self assert: #('name' 'priority') asArray equals: (self keysOf: ((self replyTo: '{"id": 4, "op": "lifecycle.self", "args": {}}') at: 'result'))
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
	self assert: #('outer' 'first' 'second' 'nested' 'other' 'stray') asArray equals: (ordered collect: [ :each | each at: 'name' ]).
	self assert: #(0 1 1 2 0 0) asArray equals: (ordered collect: [ :each | each at: 'depth' ]).
	self assert: #(20 21) asArray equals: (((ordered at: 1) at: 'family') at: 'members').
	self assert: #(31) asArray equals: (((ordered at: 3) at: 'family') at: 'members').
	self assert: 10 equals: (((ordered at: 1) at: 'family') at: 'owner').
	self assert: false equals: (((ordered at: 1) at: 'family') at: 'doomed').
	self assert: 'failed' equals: ((ordered at: 2) at: 'outcome').
	self assert: 'candidate' equals: ((ordered at: 6) at: 'mode')
]

{ #category : #tests }
ToolSessionTest >> testAnswersTheCollectionDiagnostics [
	"diag.collections (ADR-021 D.7, E.1; section 29.1, section 31; slice WS-E8.4): RuntimeDiagnostics collections under its five names — the collections so far, the total and the longest pause in milliseconds, the words the last left live, the root slots it visited — and since slice WS-E11 the eleven of the collections by trigger and by pause, counts only; a collection run meanwhile is counted, its pause within the total."
	| before after |
	before := (self replyTo: '{"id": 1, "op": "diag.collections", "args": {}}') at: 'result'.
	self assert: #('byBackstop' 'byIdle' 'byLayoutChange' 'byLocalSpaceFull' 'byRequest' 'bySave' 'byThreshold' 'count' 'lastLiveWords' 'lastRootsVisited' 'maxMillis' 'pauses10To50Ms' 'pauses1To10Ms' 'pauses50To100Ms' 'pausesBelow1Ms' 'pausesFrom100Ms' 'totalMillis') asArray equals: (self keysOf: before).
	RuntimeDiagnostics collectGarbage.
	after := (self replyTo: '{"id": 2, "op": "diag.collections", "args": {}}') at: 'result'.
	self assert: (after at: 'count') isInteger.
	self assert: (after at: 'count') > (before at: 'count').
	self assert: (after at: 'lastLiveWords') > 0.
	self assert: (after at: 'lastRootsVisited') > 0.
	self assert: (after at: 'maxMillis') <= (after at: 'totalMillis').
	self assert: (after at: 'totalMillis') >= (before at: 'totalMillis')
]

{ #category : #tests }
ToolSessionTest >> testAnswersTheLogicalStackOfAFailedEvaluation [
	"evaluationFailed carries the logical stack at the signal (ADR-021 D.5, the error-report viewer; section 31, section 28.1): frames from the signalling activation outward, each exactly { className, selector, isBlock, source } — the receiver's class, the method's selector (a block's home method's), whether it is a block, and the line of its source with the expression that it evaluates (Context >> sourceRange); no value, no address —: the division, the doit's block that do: runs (a block of the doit, its receiver nil), do: itself and the doit, and none of the session's own machinery (ToolSession, Compiler's evaluate:)."
	| error stack var frame |
	error := (self replyTo: '{"id": 1, "op": "eval.evaluate", "args": {"source": "#(7) do: [ :x | x / 0 ]"}}') at: 'error'.
	self assert: 'evaluationFailed' equals: (error at: 'tag').
	stack := error at: 'stack'.
	self assert: stack notEmpty.
	self assert: stack size <= ToolSession stackLimit.
	stack do: [ :each |
		self assert: #('className' 'isBlock' 'selector' 'source') asArray equals: (self keysOf: each).
		self assert: #('from' 'line' 'text' 'to') asArray equals: (self keysOf: (each at: 'source')).
		self assert: (each at: 'className') isString.
		self assert: (each at: 'selector') isString.
		self assert: ((each at: 'isBlock') == true or: [ (each at: 'isBlock') == false ]) ].
	frame := stack detect: [ :each | (each at: 'className') = 'SmallInteger' and: [ (each at: 'selector') = '/' ] ] ifNone: [ nil ].
	self assert: frame notNil.
	self deny: (frame at: 'isBlock').
	self assert: (stack anySatisfy: [ :each | (each at: 'isBlock') and: [ (each at: 'className') = 'UndefinedObject' ] ]).
	self assert: (stack anySatisfy: [ :each | (each at: 'selector') = 'do:' and: [ (each at: 'isBlock') not ] ]).
	self assert: 'UndefinedObject' equals: (stack last at: 'className').
	self deny: (stack last at: 'isBlock').
	self deny: (stack anySatisfy: [ :each | (each at: 'className') = 'ToolSession' ]).
	self deny: (stack anySatisfy: [ :each | (each at: 'selector') = 'evaluate:' ]).
	"The evaluated text stands in the source, and the argument nowhere else."
	frame := stack detect: [ :each | (each at: 'isBlock') ] ifNone: [ nil ].
	self assert: '#(7) do: [ :x | x / 0 ]' equals: ((frame at: 'source') at: 'text').
	self assert: 'x / 0' equals: (self markedIn: frame).
	self assert: 1 equals: ((frame at: 'source') at: 'line').
	self assert: '#(7) do: [ :x | x / 0 ]' equals: (self markedIn: stack last).
	stack do: [ :each | each removeKey: 'source' ].
	self deny: ((Json render: stack) includesSubstring: '7')
]

{ #category : #support }
ToolSessionTest >> markedIn: aFrame [
	| source |
	source := aFrame at: 'source'.
	^ (source at: 'text') copyFrom: (source at: 'from') to: (source at: 'to')
]

{ #category : #tests }
ToolSessionTest >> testAStackHasItsPlacesInABoundedTime [
	"A method that calls itself stands there many times and is compiled once. Where the source is too long for the bound, its frames say so, and those of shorter methods have their places. The evaluated text counts as a method's source."
	| long text stack deep |
	text := 'rec := [ :n | n = 0 ifTrue: [ 1 / 0 ] ifFalse: [ (rec value: n - 1) + 1 ] ]. rec value: 30'.
	deep := (((self replyTo: (self evaluateLine: '| var rec | ', text)) at: 'error') at: 'stack').
	self assert: deep size > 30.
	self assert: (deep allSatisfy: [ :each | (each includesKey: 'source') and: [ (each includesKey: 'sourceLeftOut') not ] ]).
	long := String new: ToolSession stackSourceLimit withAll: $x.
	stack := (((self replyTo: (self evaluateLine: '"' , long , '" #(7) do: [ :x | x / 0 ]')) at: 'error') at: 'stack').
	stack do: [ :each | | isText |
		isText := (each at: 'selector') = 'DoIt'.
		self assert: isText equals: (each at: 'sourceLeftOut' ifAbsent: [ false ]).
		self assert: isText not equals: (each includesKey: 'source') ].
	self assert: (stack anySatisfy: [ :each | (each at: 'selector') = '/' ]).
	self assert: (stack anySatisfy: [ :each | (each at: 'selector') = 'DoIt' ])
]

{ #category : #support }
ToolSessionTest >> evaluateLine: aString [
	^ Json render: (Dictionary new at: 'id' put: 1; at: 'op' put: 'eval.evaluate'; at: 'args' put: (Dictionary new at: 'source' put: aString; yourself); yourself)
]

{ #category : #tests }
ToolSessionTest >> testInspectsABlockAndAContext [
	"By their protocol: a block's variables by name with what they held when it got its handle, the receiver where it uses one, and the method; of a context the method alone. No protected object shows a slot, and none makes the inspector fail (§28.1, §28.2, §6.8.11). In one process here; McpEndpointTest>>testInspectsABlockOfAnEvaluation and serve.rs ask as the product does, each request in a process of its own."
	| session var ref named |
	session := ToolSession on: connection.
	ref := nil.
	named := [ :source | | fields |
		ref := (self evaluate: source in: session) at: 'object'.
		fields := (self ask: session op: 'inspect.fields' ref: ref) at: 'result'.
		self assert: 0 equals: (((self ask: session op: 'inspect.elements' args: (self args: { 'ref'. ref })) at: 'result') at: 'size').
		(fields collect: [ :each | (each at: 'name') , ' ' , (each at: 'printString') ]) asArray ].
	self assert: #('method UndefinedObject>>DoIt') asArray equals: (named value: '[ 3 ]').
	self
		assert: #('x 5' 'y 7' 'method UndefinedObject>>DoIt') asArray
		equals: (named value: '| x var y b | x := 5. y := 6. b := [ :z | [ x + y ]. z ]. y := 7. b').
	self assert: #('receiver nil' 'method UndefinedObject>>DoIt') asArray equals: (named value: '[ self ]').
	self assert: #('method UndefinedObject>>DoIt') asArray equals: (named value: 'thisContext').
	#('Task execute: [ 1 ]' 'OwnedRegion create' 'SharedRegion create' 'SharedStorage size: 1 initial: 0' 'Object >> #printString' '[ 3 ] compiledBlock'
		'[ 3 ] asSafeCallable' '(Task execute: [ 1 ]) observation' '(Task execute: [ 1 ]) cancellation' 'TransferReceiver new' 'Processor activeProcess' 'Processor'
		'[ 3 ] home' 'OwnedRegion create control' '[ 3 ] captureManifest' 'DynamicBinding default: 3' 'ProcessLocal default: 3') do: [ :source |
		ref := (self evaluate: source in: session) at: 'object'.
		#('inspect.object' 'inspect.fields' 'inspect.elements') do: [ :op |
			self assert: ((self ask: session op: op args: (self args: { 'ref'. ref })) includesKey: 'result') description: source , ': ' , op ] ]
]

{ #category : #tests }
ToolSessionTest >> testCancelsAnotherConnectionThroughTheListener [
	"server.cancelConnection { pid } (ADR-021 D.5; slice WS-E8.4): the session asks the listener actor's reference — here the fixture's — to cancel the connection of pid and answers true; a pid no connection has is notFound; this session's own process is refused with ownConnection before the listener is asked; a missing pid is a badRequest, and without a listener the operation is unavailable."
	| log listener session replies own |
	"A connection task names itself before it records its pid; this test's process does the same."
	Processor activeProcess name: 'toolCancelAsker'.
	log := SharedStorage size: 3 initial: 0.
	listener := self fixtureOn: log named: 'listenerStandIn'.
	session := ToolSession on: connection.
	session listener: listener.
	own := session ownPid.
	self assert: own isInteger.
	connection queue: '{"id": 1, "op": "server.cancelConnection", "args": {"pid": 4242}}'.
	connection queue: '{"id": 2, "op": "server.cancelConnection", "args": {"pid": 0}}'.
	connection queue: '{"id": 3, "op": "server.cancelConnection", "args": {"pid": ', own printString, '}}'.
	connection queue: '{"id": 4, "op": "server.cancelConnection", "args": {}}'.
	session run.
	replies := connection sentObjects.
	self assert: 4 equals: replies size.
	self assert: true equals: ((replies at: 1) at: 'result').
	self assert: 'notFound' equals: (((replies at: 2) at: 'error') at: 'tag').
	self assert: 'ownConnection' equals: (((replies at: 3) at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((replies at: 4) at: 'error') at: 'tag').
	(listener request: #yourself) value.
	self assert: 0 equals: (log at: 3).
	self assert: 'unavailable' equals: (((self replyTo: '{"id": 5, "op": "server.cancelConnection", "args": {"pid": 4242}}') at: 'error') at: 'tag')
]

{ #category : #tests }
ToolSessionTest >> testWritesTheSourcesAfterASaveAndARemoval [
	"Under manytalk serve --sources-dir (ADR-021 D.6; slice WS-E8.4) the session asks its sources writer — here a SourcesWriter over RecordingFiles, a plain object; the served one is an actor — after a successful code.save and code.removeMethod: the replies gain written, the class's file named, and the file holds the saved method's chunk and then no longer; a refused save writes nothing; without a writer the replies keep their shapes (testSavesAMethodThroughTheCodeModificationPath)."
	| files path var session var save var removal var refusal var text |
	files := RecordingFiles new.
	path := '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	files at: path put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	[ session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolWrittenSave
	^ #written' category: 'checks' epoch: nil).
	connection queue: (self saveRequest: 2 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolWrittenSave ^' category: 'checks' epoch: nil).
	session step; step.
	save := (connection sentObjects at: 1) at: 'result'.
	self assert: #('category' 'epoch' 'selector' 'warnings' 'written') asArray equals: (self keysOf: save).
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (save at: 'written').
	self assert: #() asArray equals: (save at: 'warnings').
	text := files textAt: path.
	self assert: (text includesSubstring: 'ToolSessionEditFixture >> toolWrittenSave [').
	refusal := (connection sentObjects at: 2) at: 'error'.
	self assert: 'compileFailed' equals: (refusal at: 'tag').
	self assert: text equals: (files textAt: path).
	connection queue: '{"id": 3, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "toolWrittenSave"}}'.
	session step.
	removal := (connection sentObjects at: 3) at: 'result'.
	self assert: #('epoch' 'warnings' 'written') asArray equals: (self keysOf: removal).
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (removal at: 'written').
	self deny: ((files textAt: path) includesSubstring: 'toolWrittenSave').
	self assert: (files textAt: path) equals: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture) ]
		ensure: [ self removeSelector: #toolWrittenSave from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testSavesAndWritesAMethodWhoseNameBeginsWithAnyLetter [
	"The browser's save of a selector that begins with a letter outside ASCII: installed, and its pattern whole in the class's file (ADR-021's amendment on it)."
	| files path var session var id var text |
	files := RecordingFiles new.
	path := '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	files at: path put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	[ session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	id := 0.
	{ 'änder ^ #ohne' -> #änder. 'ändere: x ^ x' -> #ändere:. 'ändere: x zu: y ^ { x. y }' -> #ändere:zu:. '数える ^ 3' -> #数える } do: [ :each | | result |
		id := id + 1.
		connection queue: (self saveRequest: id class: 'ToolSessionEditFixture' side: 'instance' source: each key category: 'checks' epoch: nil).
		session step.
		result := (connection sentObjects at: id) at: 'result'.
		self assert: each value asString equals: (result at: 'selector').
		self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (result at: 'written') ].
	text := files textAt: path.
	#('änder [' 'ändere: x [' 'ändere: x zu: y [' '数える [') do: [ :each |
		self assert: (text includesSubstring: 'ToolSessionEditFixture >> ', each) ].
	self assert: #(1 2) asArray equals: (ToolSessionEditFixture new ändere: 1 zu: 2) ]
		ensure: [ #(#änder #ändere: #ändere:zu: #数える) do: [ :each | self removeSelector: each from: ToolSessionEditFixture ] ]
]

{ #category : #tests }
ToolSessionTest >> testReportsAFileNotWrittenAsAWarning [
	"A file the sources writer cannot write (ADR-021 D.6) is a warning of the save's reply naming it, written empty — never an error: the method is installed and stays."
	| files var reply |
	files := RecordingFiles new.
	files refuse: '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	[ | session |
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolUnwritten ^ #kept' category: 'checks' epoch: nil).
	session step.
	reply := (connection sentObjects at: 1) at: 'result'.
	self assert: #() asArray equals: (reply at: 'written').
	self assert: 1 equals: (reply at: 'warnings') size.
	self assert: (((reply at: 'warnings') at: 1) beginsWith: 'Web-Tools/ToolSessionEditFixture.class.st was not written').
	self assert: #kept equals: ToolSessionEditFixture new toolUnwritten ]
		ensure: [ self removeSelector: #toolUnwritten from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testExportLeavesOutTheGeneratedMethodAndRendersTheType [
	"The export's fix (ADR-021 D.1, F.1; slice WS-E8.4): code.export leaves out a class side's generated initializeDeclaredBindings — the boot refuses it in a source (WS-B7.1's Duplicate) — and keeps the hand-written methods; definitionOf: renders #type as Behavior >> instanceShape answers it — bytes, words, immediate; nothing for pointers —, and with the extras a sources directory's file supplies, #variable and #exportDescriber, which ClassDefinitionReader reads back."
	| text session header definition |
	text := ((self replyTo: '{"id": 1, "op": "code.export", "args": {"name": "ClassSideFormsFixture"}}') at: 'result') at: 'tonel'.
	self deny: (text includesSubstring: '>> initializeDeclaredBindings [').
	self assert: (text includesSubstring: 'ClassSideFormsFixture class >> defaultRule [').
	self assert: (text includesSubstring: '''local Cache := [ Dictionary new ]''').
	session := ToolSession on: nil.
	self assert: ((session definitionOf: ByteArray) includesSubstring: '#type : #variableByte').
	self assert: ((session definitionOf: Float) includesSubstring: '#type : #variableWord').
	self assert: ((session definitionOf: SmallInteger) includesSubstring: '#type : #immediate').
	self deny: ((session definitionOf: Array) includesSubstring: '#type').
	self assert: #pointers equals: Array instanceShape.
	self assert: #bytes equals: String instanceShape.
	header := session definitionOf: ToolSessionEditFixture extras: (Dictionary new at: 'type' put: #variable; at: 'exportDescriber' put: #describeForExport; yourself).
	definition := ClassDefinitionReader read: header.
	self assert: #variable equals: definition type.
	self assert: #describeForExport equals: definition exportDescriber.
	self assert: #variableByte equals: (ClassDefinitionReader read: (session definitionOf: ByteArray extras: (Dictionary new at: 'type' put: #variable; yourself))) type
]

{ #category : #support }
ToolSessionTest >> saveRequest: id class: aClassName side: aSide source: aSource category: aCategoryOrNil epoch: anEpochOrNil [
	"The JSON text of a code.save request."
	| args |
	args := Dictionary new
		at: 'class' put: aClassName;
		at: 'side' put: aSide;
		at: 'source' put: aSource;
		yourself.
	aCategoryOrNil isNil ifFalse: [ args at: 'category' put: aCategoryOrNil ].
	anEpochOrNil isNil ifFalse: [ args at: 'epoch' put: anEpochOrNil ].
	^ Json render: (Dictionary new at: 'id' put: id; at: 'op' put: 'code.save'; at: 'args' put: args; yourself)
]

{ #category : #support }
ToolSessionTest >> removeSelector: aSymbol from: aBehavior [
	"A test's clean-up: remove aSymbol from aBehavior when it is there."
	(aBehavior includesSelector: aSymbol) ifTrue: [ aBehavior removeSelector: aSymbol ]
]

{ #category : #support }
ToolSessionTest >> install: aSource in: aBehavior [
	"Install the method aSource spells in aBehavior behind every session's back, as another tab would."
	| method |
	method := Compiler compile: aSource in: aBehavior classified: #checks.
	aBehavior addSelector: method selector withMethod: method
]

{ #category : #tests }
ToolSessionTest >> testWarnsOfAMethodWhoseWholeBodyIsOneBlock [
	"A source in a Tonel file's brackets compiles to a block nothing evaluates: code.save saves it, as
	written, and warns; the bare body, a block that is answered or sent a message, and a body of more
	than the block bring no warning, nor does a primitive's fallback. code.defineClass's methods go through
	the same check, the class side named."
	| session var name var warnings |
	session := ToolSession on: connection.
	self
		assert: { 'toolSaved: the whole body is one block, which nothing evaluates, so the method answers self: write the statements without the brackets of a Tonel file' }
		equals: (session blockBodyWarningsOf: 'toolSaved [
	^ 42
]' classSide: false).
	#('toolSaved <primitive: #identityHash> [ ^ 42 ]' 'toolSaved ^ 42' 'toolSaved ^ [ 42 ]' 'toolSaved [ 42 ] value' 'toolSaved | a | a := 1. [ a ]' 'toolSaved' 'toolSaved [') do: [ :each |
		self assert: #() equals: (session blockBodyWarningsOf: each classSide: false) ].
	[ connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolSaved [ ^ 42 ]' category: 'checks' epoch: nil).
	session step.
	warnings := ((connection sentObjects at: 1) at: 'result') at: 'warnings'.
	self assert: 1 equals: warnings size.
	self assert: (warnings first beginsWith: 'toolSaved: the whole body is one block').
	name := (self freshName: 'BlockBody') asString.
	warnings := ((self ask: session op: 'code.defineClass' args: (self args: {
		'package'. self scratchPackageIn: session.
		'definition'. self header: name keys: ', #superclass : #IdentityObject, #category : ''Checks'''.
		'comment'. 'Defined by ToolSessionTest.'.
		'methods'. {
			self args: { 'side'. 'instance'. 'source'. 'aa ^ 1'. 'category'. 'checks' }.
			self args: { 'side'. 'class'. 'source'. 'aa [ ^ 2 ]'. 'category'. 'checks' } } })) at: 'result') at: 'warnings'.
	self assert: 1 equals: warnings size.
	self assert: (warnings first beginsWith: 'class >> aa: the whole body is one block') ]
		ensure: [ self removeSelector: #toolSaved from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testSavesAMethodThroughTheCodeModificationPath [
	"code.save (ADR-021 D.1, C.2; section 28.3): the source compiled in the class's scope and installed through addSelector:withMethod:, the reply { selector, category, epoch, warnings } with the epoch read after the install, the method callable; code.source answers the new source with its category and an epoch of its own; a second save under the selector replaces the method, with a later epoch and no category. The method is removed again."
	| var session var reply var source var again |
	[ session := ToolSession on: connection.
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolSaved
	"saved by ToolSessionTest"
	^ #saved' category: 'checks' epoch: nil).
	connection queue: '{"id": 2, "op": "code.source", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "toolSaved"}}'.
	session step; step.
	reply := (connection sentObjects at: 1) at: 'result'.
	self assert: #('category' 'epoch' 'selector' 'warnings') asArray equals: (self keysOf: reply).
	self assert: 'toolSaved' equals: (reply at: 'selector').
	self assert: 'checks' equals: (reply at: 'category').
	self assert: (reply at: 'epoch') isInteger.
	self assert: #() asArray equals: (reply at: 'warnings').
	self assert: #saved equals: ToolSessionEditFixture new toolSaved.
	source := (connection sentObjects at: 2) at: 'result'.
	self assert: ((source at: 'source') beginsWith: 'toolSaved').
	self assert: ((source at: 'source') includesSubstring: '^ #saved').
	self assert: 'checks' equals: (source at: 'category').
	self assert: (source at: 'epoch') >= (reply at: 'epoch').
	connection queue: (self saveRequest: 3 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolSaved ^ #replaced' category: nil epoch: nil).
	session step.
	again := (connection sentObjects at: 3) at: 'result'.
	self assert: 'toolSaved' equals: (again at: 'selector').
	self assert: (again at: 'category') isNil.
	self assert: (again at: 'epoch') > (reply at: 'epoch').
	self assert: #replaced equals: ToolSessionEditFixture new toolSaved ]
		ensure: [ self removeSelector: #toolSaved from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testReportsACompileErrorAtItsPosition [
	"compileFailed { line, column, text } (D.1): a source that does not compile is refused with the compiler's line and column and its message, nothing installed; a save without a source is a badRequest, one into an unknown class notFound."
	| var reply error |
	reply := self replyTo: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolBroken
	^ bar baz' category: 'checks' epoch: nil).
	error := reply at: 'error'.
	self assert: #('column' 'line' 'tag' 'text') asArray equals: (self keysOf: error).
	self assert: 'compileFailed' equals: (error at: 'tag').
	self assert: 2 equals: (error at: 'line').
	self assert: 4 equals: (error at: 'column').
	self assert: ((error at: 'text') includesSubstring: 'undeclared variable bar').
	self deny: (ToolSessionEditFixture includesSelector: #toolBroken).
	reply := self replyTo: '{"id": 2, "op": "code.save", "args": {"class": "ToolSessionEditFixture", "side": "instance"}}'.
	self assert: 'badRequest' equals: ((reply at: 'error') at: 'tag').
	reply := self replyTo: (self saveRequest: 3 class: 'NoSuchClassAnywhere' side: 'instance' source: 'foo ^ 1' category: nil epoch: nil).
	self assert: 'notFound' equals: ((reply at: 'error') at: 'tag')
]

{ #category : #tests }
ToolSessionTest >> testRefusesAStaleSave [
	"C.2's staleness check: a save carrying the epoch at which the session answered the source is refused as stale { epoch } once the method was replaced behind the session's back, the image unchanged; a save carrying the epoch the refusal answers goes through and overwrites; a change to another method meanwhile is not staleness for this one."
	| var session var loaded var reply |
	[ session := ToolSession on: connection.
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolStale ^ 1' category: 'checks' epoch: nil).
	connection queue: '{"id": 2, "op": "code.source", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "toolStale"}}'.
	session step; step.
	loaded := ((connection sentObjects at: 2) at: 'result') at: 'epoch'.
	self install: 'toolStale ^ 2' in: ToolSessionEditFixture.
	connection queue: (self saveRequest: 3 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolStale ^ 3' category: 'checks' epoch: loaded).
	session step.
	reply := connection sentObjects at: 3.
	self assert: #('epoch' 'tag' 'text') asArray equals: (self keysOf: (reply at: 'error')).
	self assert: 'stale' equals: ((reply at: 'error') at: 'tag').
	self assert: ((reply at: 'error') at: 'epoch') isInteger.
	self assert: 2 equals: ToolSessionEditFixture new toolStale.
	connection queue: (self saveRequest: 4 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolStale ^ 3' category: 'checks' epoch: ((reply at: 'error') at: 'epoch')).
	session step.
	self assert: 'toolStale' equals: (((connection sentObjects at: 4) at: 'result') at: 'selector').
	self assert: 3 equals: ToolSessionEditFixture new toolStale.
	self install: 'toolStaleOther ^ 0' in: ToolSessionEditFixture.
	connection queue: (self saveRequest: 5 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolStale ^ 4' category: 'checks' epoch: (((connection sentObjects at: 4) at: 'result') at: 'epoch')).
	session step.
	self assert: ((connection sentObjects at: 5) includesKey: 'result').
	self assert: 4 equals: ToolSessionEditFixture new toolStale ]
		ensure: [
			self removeSelector: #toolStale from: ToolSessionEditFixture.
			self removeSelector: #toolStaleOther from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testRefusesAProtectedSelectorOfAValueClass [
	"D.2, section 28.3, section 1.10: a save of = into a value class compiles but is refused before effect by behaviorInstallMethod — refused { reason, properties } with ProtectedSemanticsError and the selector — and the class stays without it, its values compared by the descriptor."
	| reply error |
	reply := self replyTo: (self saveRequest: 1 class: 'ToolSessionValueFixture' side: 'instance' source: '= other ^ true' category: 'comparing' epoch: nil).
	error := reply at: 'error'.
	self assert: #('properties' 'reason' 'tag' 'text') asArray equals: (self keysOf: error).
	self assert: 'refused' equals: (error at: 'tag').
	self assert: 'ProtectedSemanticsError' equals: (error at: 'reason').
	self assert: #('=') asArray equals: (error at: 'properties').
	self assert: ((error at: 'text') includesSubstring: 'ProtectedSemanticsError').
	self deny: (ToolSessionValueFixture includesSelector: #=).
	self assert: (ToolSessionValueFixture x: 1) = (ToolSessionValueFixture x: 1).
	self deny: (ToolSessionValueFixture x: 1) = (ToolSessionValueFixture x: 2)
]

{ #category : #tests }
ToolSessionTest >> testRefusesASaveInsideATransaction [
	"Section 28.3: code modification is refused before effect inside a transaction (TransactionEffectError). No served path reaches a session's dispatch from inside one — an evaluation's transaction ends before the next message —, but asked so, the session answers refused with that reason for a save and for a removal, and nothing changes."
	| session replies |
	session := ToolSession on: connection.
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolInTransaction ^ 1' category: nil epoch: nil).
	connection queue: '{"id": 2, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "original"}}'.
	Transaction atomic: [ session step; step ].
	replies := connection sentObjects.
	self assert: 2 equals: replies size.
	self assert: 'refused' equals: (((replies at: 1) at: 'error') at: 'tag').
	self assert: 'TransactionEffectError' equals: (((replies at: 1) at: 'error') at: 'reason').
	self deny: (ToolSessionEditFixture includesSelector: #toolInTransaction).
	self assert: 'refused' equals: (((replies at: 2) at: 'error') at: 'tag').
	self assert: 'TransactionEffectError' equals: (((replies at: 2) at: 'error') at: 'reason').
	self assert: #('original') asArray equals: (((replies at: 2) at: 'error') at: 'properties').
	self assert: (ToolSessionEditFixture includesSelector: #original)
]

{ #category : #tests }
ToolSessionTest >> testRemovesAMethod [
	"code.removeMethod { class, side, selector } → { epoch } (D.1, C.2): a class-side method goes through removeSelector:, the epoch advanced past the save's; notFound for a method the class does not define itself and for an unknown class, badRequest without a selector."
	| var replies var saved var removed |
	[ connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'class' source: 'toolRemoved ^ 1' category: 'checks' epoch: nil).
	connection queue: '{"id": 2, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "class", "selector": "toolRemoved"}}'.
	connection queue: '{"id": 3, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "class", "selector": "toolRemoved"}}'.
	connection queue: '{"id": 4, "op": "code.removeMethod", "args": {"class": "NoSuchClassAnywhere", "side": "instance", "selector": "x"}}'.
	connection queue: '{"id": 5, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "instance"}}'.
	replies := self runSession.
	self assert: 5 equals: replies size.
	saved := (replies at: 1) at: 'result'.
	self deny: (ToolSessionEditFixture class includesSelector: #toolRemoved).
	removed := (replies at: 2) at: 'result'.
	self assert: #('epoch') asArray equals: (self keysOf: removed).
	self assert: (removed at: 'epoch') > (saved at: 'epoch').
	self assert: 'notFound' equals: (((replies at: 3) at: 'error') at: 'tag').
	self assert: 'notFound' equals: (((replies at: 4) at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((replies at: 5) at: 'error') at: 'tag') ]
		ensure: [ self removeSelector: #toolRemoved from: ToolSessionEditFixture class ]
]

{ #category : #tests }
ToolSessionTest >> testPushesCodeChangesToSubscribedSessions [
	"code.subscribe and code.changed (ADR-021 C.7; ADR-014 section 5's first planned subscriber): a session that subscribed receives, between two polls, every SystemChange the notifier publishes as { kind, class, side, selector, epoch } — here another session's save of a class-side method (#methodAdded), its second save (#methodChanged) and its removal (#methodRemoved), with increasing epochs —; after code.unsubscribe nothing more arrives."
	| var watcher var editor var events |
	[ watcher := ToolSession on: connection.
	connection queue: '{"id": 1, "op": "code.subscribe", "args": {}}'.
	watcher step.
	self assert: watcher isSubscribedToChanges.
	self assert: watcher changeQueue notNil.
	editor := ToolSession on: (RecordingConnection new
		queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'class' source: 'toolAnnounced ^ 1' category: 'checks' epoch: nil);
		queue: (self saveRequest: 2 class: 'ToolSessionEditFixture' side: 'class' source: 'toolAnnounced ^ 2' category: 'checks' epoch: nil);
		queue: '{"id": 3, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "class", "selector": "toolAnnounced"}}';
		yourself).
	editor run.
	SystemChangeNotifier flush.
	self assert: watcher pump.
	events := (connection sentObjects select: [ :each | each includesKey: 'event' ]) collect: [ :each | each at: 'data' ].
	events := events select: [ :each | (each at: 'selector') = 'toolAnnounced' ].
	self assert: #('methodAdded' 'methodChanged' 'methodRemoved') asArray equals: (events collect: [ :each | each at: 'kind' ]) asArray.
	self assert: #('class' 'epoch' 'kind' 'selector' 'side') asArray equals: (self keysOf: events first).
	self assert: (events allSatisfy: [ :each | (each at: 'class') = 'ToolSessionEditFixture' and: [ (each at: 'side') = 'class' ] ]).
	self assert: ((events at: 1) at: 'epoch') < ((events at: 2) at: 'epoch').
	self assert: ((events at: 2) at: 'epoch') < ((events at: 3) at: 'epoch').
	self assert: (connection sentObjects allSatisfy: [ :each | (each includesKey: 'event') not or: [ (each at: 'event') = 'code.changed' ] ]).
	connection queue: '{"id": 2, "op": "code.unsubscribe", "args": {}}'.
	watcher step.
	self deny: watcher isSubscribedToChanges.
	self install: 'toolAnnounced ^ 3' in: ToolSessionEditFixture class.
	SystemChangeNotifier flush.
	self assert: watcher pump.
	self assert: 3 equals: (connection sentObjects count: [ :each | (each includesKey: 'event') and: [ ((each at: 'data') at: 'selector') = 'toolAnnounced' ] ]) ]
		ensure: [ self removeSelector: #toolAnnounced from: ToolSessionEditFixture class ]
]

{ #category : #tests }
ToolSessionTest >> testStreamsChangesWithTheirSeqOriginAndPackage [
	"changes.subscribe { since } (ADR-035 K.3; slice WS-MV1): the reply names the seq published last; a change after since is replayed from the notifier's ring, every later one pushed as changes.changed with code.changed's fields and seq, package, origin (the writer, in the change journal's words) and workspace; a change no record announced — through a primitive method of a program's own name — is pushed as changes.gap { lost } after the notifier's first flush (the review's M1); the reply names the stream's life and every event its time (n3, m3); a mistyped since is a badRequest; after changes.unsubscribe nothing more arrives."
	| var watcher var base var reply var events var gaps |
	[ watcher := ToolSession on: connection.
	base := SystemChangeNotifier latestSeq.
	self install: 'toolStreamed ^ 0' in: ToolSessionEditFixture.
	connection queue: '{"id": 1, "op": "changes.subscribe", "args": {"since": ', base printString, '}}'.
	watcher step.
	reply := connection sentObjects detect: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 1 ].
	self assert: ((reply at: 'result') at: 'seq') > base.
	self assert: watcher isSubscribedToStream.
	ChangeJournal writer: 'browser session 9' during: [ self install: 'toolStreamed ^ 1' in: ToolSessionEditFixture ].
	SystemChangeNotifier flush.
	SystemChangeNotifier flush.
	self assert: watcher pump.
	ToolSessionEditFixture class
		addSelector: #sneakInstall:with:
		withMethod: (Compiler compile: 'sneakInstall: aSelector with: aMethod <primitive: #behaviorInstallMethod> ^ nil' in: ToolSessionEditFixture class classified: #checks).
	SystemChangeNotifier flush.
	self assert: watcher pump.
	ToolSessionEditFixture sneakInstall: #toolUnannounced with: (Compiler compile: 'toolUnannounced ^ 2' in: ToolSessionEditFixture classified: #checks).
	SystemChangeNotifier flush.
	self assert: watcher pump.
	events := (connection sentObjects select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'changes.changed' ]) collect: [ :each | each at: 'data' ].
	events := events select: [ :each | (each at: 'selector') = 'toolStreamed' ].
	self assert: #('methodAdded' 'methodChanged') asArray equals: (events collect: [ :each | each at: 'kind' ]) asArray.
	self assert: #('class' 'epoch' 'kind' 'origin' 'package' 'selector' 'seq' 'side' 'time' 'workspace') asArray equals: (self keysOf: events first).
	self assert: ((events at: 2) at: 'time') isInteger.
	self assert: ((reply at: 'result') at: 'life') isInteger.
	self assert: ((events at: 1) at: 'seq') + 1 <= ((events at: 2) at: 'seq').
	self assert: ((events at: 1) at: 'seq') > base.
	self assert: 'Web-Tools' equals: ((events at: 2) at: 'package').
	self assert: 'browser session 9' equals: ((events at: 2) at: 'origin').
	self assert: ((events at: 1) at: 'origin') isNil.
	gaps := (connection sentObjects select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'changes.gap' ]) collect: [ :each | each at: 'data' ].
	self assert: 1 equals: gaps size.
	self assert: 1 equals: (gaps first at: 'lost').
	connection queue: '{"id": 2, "op": "changes.subscribe", "args": {"since": -1}}'.
	watcher step.
	self assert: 'badRequest' equals: (((connection sentObjects detect: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 2 ]) at: 'error') at: 'tag').
	connection queue: '{"id": 3, "op": "changes.unsubscribe", "args": {}}'.
	watcher step.
	self deny: watcher isSubscribedToStream.
	self install: 'toolStreamed ^ 3' in: ToolSessionEditFixture.
	SystemChangeNotifier flush.
	self assert: watcher pump.
	self assert: 2 equals: (connection sentObjects count: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'changes.changed' and: [ ((each at: 'data') at: 'selector') = 'toolStreamed' ] ]) ]
		ensure: [
			self removeSelector: #toolStreamed from: ToolSessionEditFixture.
			(ToolSessionEditFixture includesSelector: #toolUnannounced) ifTrue: [ ToolSessionEditFixture removeSelector: #toolUnannounced ].
			(ToolSessionEditFixture class includesSelector: #sneakInstall:with:) ifTrue: [ ToolSessionEditFixture class removeSelector: #sneakInstall:with: ].
			SystemChangeNotifier flush.
			SystemChangeNotifier flush ]
]

{ #category : #tests }
ToolSessionTest >> testExportsAClassAndAPackageAsTonel [
	"code.export { name } → { tonel, files } (D.1): a class's file in the corpus's form — the comment, the header, every own method under its category, the class side first — read back by the Rust Tonel reader as the corpus file; notFound and badRequest. The one tiny fixture class keeps the render light under GC stress (rendering is allocation-heavy); crates/manytalk/tests/export.rs covers a large class, a package's { tonel, files } and a cross-package extension file headless, where no GC stress applies."
	| result file text |
	result := (self replyTo: '{"id": 1, "op": "code.export", "args": {"name": "ToolSessionEditFixture"}}') at: 'result'.
	self assert: #('files' 'tonel') asArray equals: (self keysOf: result).
	self assert: 1 equals: (result at: 'files') size.
	file := (result at: 'files') first.
	self assert: 'Web-Tools/ToolSessionEditFixture.class.st' equals: (file at: 'path').
	text := file at: 'tonel'.
	self assert: text equals: (result at: 'tonel').
	self assert: (text beginsWith: '"Fixture of ToolSessionTest').
	self assert: (text includesSubstring: '"
Class {
	#name : #ToolSessionEditFixture,
	#superclass : #IdentityObject,
	#category : ''Web-Tools''
}

{ #category : #fixture }
ToolSessionEditFixture class >> classOriginal [
	^ #classOriginal
]

{ #category : #fixture }
ToolSessionEditFixture >> original [
	^ #original
]
').
	self assert: 'notFound' equals: (((self replyTo: '{"id": 4, "op": "code.export", "args": {"name": "NoSuchClassAnywhere"}}') at: 'error') at: 'tag').
	self assert: 'notFound' equals: (((self replyTo: '{"id": 5, "op": "code.export", "args": {"package": "Nope-Nothing"}}') at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((self replyTo: '{"id": 6, "op": "code.export", "args": {}}') at: 'error') at: 'tag')
]

{ #category : #support }
ToolSessionTest >> evaluate: aSource in: aSession [
	"The result of eval.evaluate of aSource, asked through aSession's connection — the test's connection — in one step."
	connection queue: (Json render: (Dictionary new
		at: 'id' put: 1;
		at: 'op' put: 'eval.evaluate';
		at: 'args' put: (Dictionary new at: 'source' put: aSource; yourself);
		yourself)).
	aSession step.
	^ connection sentObjects last at: 'result'
]

{ #category : #support }
ToolSessionTest >> ask: aSession op: anOperation ref: aRef [
	"The reply aSession gives to the inspector operation anOperation on aRef, asked through its connection — the test's connection — in one step."
	connection queue: '{"id": 1, "op": "' , anOperation , '", "args": {"ref": ' , aRef printString , '}}'.
	aSession step.
	^ connection sentObjects last
]

{ #category : #support }
ToolSessionTest >> foreignAliasKeptBy: aControlHolder [
	"Another principal's object (section 4.2, 34.1): the retained alias of the root of a unit an actor took — a keeper actor of ToolSessionInspectFixture, spawned here, whose control aControlHolder's first cell receives so that the test can close it — as PrimitiveBarrierTest makes one. A process holds no reference to another process's owned storage outside a borrow (section 7), so an actor's storage stands for another principal's here."
	| control envelope root |
	control := Actor spawn: ToolSessionInspectFixture with: (ActorSpec named: 'toolInspectKeeper').
	aControlHolder at: 1 put: control.
	envelope := ToolSessionInspectFixture argumentFor: [ Array with: #toolInspectSecret with: 42 ].
	root := envelope root.
	control reference send: #keep: with: envelope.
	(control reference request: #yourself) value.
	^ root
]

{ #category : #tests }
ToolSessionTest >> testEvaluationAnswersAHandleForAValueWithState [
	"eval.evaluate answers, beside printString and className, object — the handle of its value among the session's inspected objects (ADR-021 D.3) — for a value with state, a value or an identity object, and none for an immediate (a SmallInteger, a Character) or for nil, true and false; the same object evaluated again keeps its handle, and a failed evaluation keeps nothing."
	| session fraction collection first again |
	session := ToolSession on: connection.
	#('3 + 4' '$a' 'nil' 'true' 'false') do: [ :source |
		self deny: ((self evaluate: source in: session) includesKey: 'object') ].
	fraction := self evaluate: '3/4' in: session.
	collection := self evaluate: 'OrderedCollection new' in: session.
	first := self evaluate: 'Transcript' in: session.
	again := self evaluate: 'Transcript' in: session.
	self assert: { 'Fraction'. 'OrderedCollection'. 'TranscriptStream' }
		equals: { fraction at: 'className'. collection at: 'className'. first at: 'className' }.
	self assert: (fraction at: 'object') isInteger.
	self assert: (collection at: 'object') > (fraction at: 'object').
	self assert: (first at: 'object') equals: (again at: 'object').
	connection queue: '{"id": 9, "op": "eval.evaluate", "args": {"source": "1 / 0"}}'.
	session step.
	self assert: 'evaluationFailed' equals: ((connection sentObjects last at: 'error') at: 'tag').
	self assert: 3 equals: session inspectedObjects size.
	self assert: (3/4) equals: session inspectedObjects first.
	self assert: Transcript == session inspectedObjects last
]

{ #category : #tests }
ToolSessionTest >> testInspectsAValueWithItsDescriptor [
	"inspect.object of a value (ADR-021 D.3; section 1.7.1, 2.2): kind value, isValue, the definitive identity hash and the semantic hash — the same for a value (section 1.1) —, not retired, and its class's descriptor: version, fields, equality key and its privileged domain, numeric; inspect.fields answers its fields through instVarAt: — immediates here, so without handles —, each readable."
	| session ref object descriptor fields |
	session := ToolSession on: connection.
	ref := (self evaluate: '3/4' in: session) at: 'object'.
	object := (self ask: session op: 'inspect.object' ref: ref) at: 'result'.
	self assert: #('className' 'descriptor' 'hash' 'identityHash' 'isValue' 'kind' 'printString' 'ref' 'retired') asArray equals: (self keysOf: object).
	self assert: { ref. 'Fraction'. 'value'. true. false. (3/4) printString }
		equals: { object at: 'ref'. object at: 'className'. object at: 'kind'. object at: 'isValue'. object at: 'retired'. object at: 'printString' }.
	self assert: (3/4) hash equals: (object at: 'hash').
	self assert: (object at: 'hash') equals: (object at: 'identityHash').
	descriptor := object at: 'descriptor'.
	self assert: { 1. #('numerator' 'denominator') asArray. #('numerator' 'denominator') asArray. 'numeric' }
		equals: { descriptor at: 'version'. descriptor at: 'fields'. descriptor at: 'equalityKey'. descriptor at: 'domain' }.
	fields := (self ask: session op: 'inspect.fields' ref: ref) at: 'result'.
	self assert: #('numerator' 'denominator') asArray equals: (fields collect: [ :each | each at: 'name' ]).
	self assert: #('3' '4') asArray equals: (fields collect: [ :each | each at: 'printString' ]).
	self assert: (fields allSatisfy: [ :each |
		(each at: 'readable') and: [ (each at: 'className') = 'SmallInteger' and: [ (each includesKey: 'ref') not ] ] ])
]

{ #category : #tests }
ToolSessionTest >> testInspectsAnIdentityObjectAndNavigatesItsFields [
	"inspect.object of an identity object (ADR-021 D.3; section 2.2, 28.1): kind identity, not a value, its definitive identity hash, its semantic hash, no descriptor; inspect.fields answers its named instance variables in slot order through instVarAt:, the field with state with a handle of its own — the collection's internal Array —, which inspect.object then describes: the navigation through handles."
	| session ref object fields array element |
	session := ToolSession on: connection.
	ref := (self evaluate: 'OrderedCollection new add: 3; add: 4; yourself' in: session) at: 'object'.
	object := (self ask: session op: 'inspect.object' ref: ref) at: 'result'.
	self assert: #('className' 'hash' 'identityHash' 'isValue' 'kind' 'printString' 'ref' 'retired') asArray equals: (self keysOf: object).
	self assert: { 'OrderedCollection'. 'identity'. false. false. 'an OrderedCollection(3 4)' }
		equals: { object at: 'className'. object at: 'kind'. object at: 'isValue'. object at: 'retired'. object at: 'printString' }.
	self assert: session inspectedObjects last identityHash equals: (object at: 'identityHash').
	self assert: (object at: 'hash') isInteger.
	fields := (self ask: session op: 'inspect.fields' ref: ref) at: 'result'.
	self assert: #('array' 'firstIndex' 'lastIndex') asArray equals: (fields collect: [ :each | each at: 'name' ]).
	array := fields first.
	self assert: { 'Array'. true } equals: { array at: 'className'. array at: 'readable' }.
	self assert: (array at: 'ref') isInteger.
	self deny: ((fields at: 2) includesKey: 'ref').
	self assert: 'SmallInteger' equals: ((fields at: 2) at: 'className').
	element := (self ask: session op: 'inspect.object' ref: (array at: 'ref')) at: 'result'.
	self assert: { 'Array'. 'identity'. array at: 'ref' } equals: { element at: 'className'. element at: 'kind'. element at: 'ref' }.
	self assert: (session inspectedObjects detect: [ :each | each class == Array ]) printString equals: (element at: 'printString').
	self assert: ((element at: 'printString') includesSubstring: '3 4')
]

{ #category : #tests }
ToolSessionTest >> testKindsOfInspectedObjects [
	"inspect.object's kind (ADR-021 D.3): a class and a metaclass are class; a Future, a SharedRegion and an ActorReference are protocol objects (the protocol classes of ADR-011 C.5), whose state is their protocol's, so they list no named instance variables; a String is a value and an Array an identity object."
	| session kinds future |
	session := ToolSession on: connection.
	kinds := #('Fraction' 'Fraction class' '[ 3 ] future' 'SharedRegion create' 'Transcript service' '''text''' 'Array new: 2') collect: [ :source |
		| ref |
		ref := (self evaluate: source in: session) at: 'object'.
		((self ask: session op: 'inspect.object' ref: ref) at: 'result') at: 'kind' ].
	self assert: #('class' 'class' 'protocol' 'protocol' 'protocol' 'value' 'identity') asArray equals: kinds.
	future := (self evaluate: '[ 4 ] future' in: session) at: 'object'.
	self assert: #() asArray equals: ((self ask: session op: 'inspect.fields' ref: future) at: 'result')
]

{ #category : #tests }
ToolSessionTest >> testObservesTheIdOnRequestOnlyAndRefusesAValues [
	"inspect.id (ADR-021 D.3; section 2.1, 2.5): the numeric object ID is answered on request only — inspect.object never carries it — as IdentityObject >> objectId answers it, the same on a second request; a value has none, and its request is refused before any reservation: refused, reason MessageNotUnderstood, the property objectId."
	| session collection value object first second refusal |
	session := ToolSession on: connection.
	collection := (self evaluate: 'OrderedCollection new' in: session) at: 'object'.
	value := (self evaluate: '3/4' in: session) at: 'object'.
	object := (self ask: session op: 'inspect.object' ref: collection) at: 'result'.
	self deny: (object includesKey: 'id').
	self deny: (object includesKey: 'objectId').
	first := (self ask: session op: 'inspect.id' ref: collection) at: 'result'.
	second := (self ask: session op: 'inspect.id' ref: collection) at: 'result'.
	self assert: #('id') asArray equals: (self keysOf: first).
	self assert: (first at: 'id') isInteger.
	self assert: (first at: 'id') equals: (second at: 'id').
	self assert: (session inspectedObjects detect: [ :each | each class == OrderedCollection ]) objectId equals: (first at: 'id').
	refusal := (self ask: session op: 'inspect.id' ref: value) at: 'error'.
	self assert: { 'refused'. 'MessageNotUnderstood'. #('objectId') asArray }
		equals: { refusal at: 'tag'. refusal at: 'reason'. refusal at: 'properties' }.
	self assert: ((refusal at: 'text') includesSubstring: 'value')
]

{ #category : #tests }
ToolSessionTest >> testReleasesAHandleWhichAnswersNotFoundAfterwards [
	"inspect.release (ADR-021 D.3): true, and the object is no longer kept — every operation on its ref answers notFound afterwards, as for a ref this session never handed out —; the released handle is never handed out again, the next object getting a new one; a missing or mistyped ref is a badRequest."
	| session ref |
	session := ToolSession on: connection.
	ref := (self evaluate: 'OrderedCollection new' in: session) at: 'object'.
	self assert: true equals: ((self ask: session op: 'inspect.release' ref: ref) at: 'result').
	self deny: (session inspectedHandles includes: ref).
	#('inspect.object' 'inspect.fields' 'inspect.id' 'inspect.release' 'diag.owner') do: [ :op |
		self assert: 'notFound' equals: (((self ask: session op: op ref: ref) at: 'error') at: 'tag').
		self assert: 'notFound' equals: (((self ask: session op: op ref: 999) at: 'error') at: 'tag') ].
	self assert: ref + 1 equals: ((self evaluate: 'OrderedCollection new' in: session) at: 'object').
	self assert: 'badRequest' equals: (((self replyTo: '{"id": 1, "op": "inspect.object", "args": {}}') at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((self replyTo: '{"id": 2, "op": "inspect.fields", "args": {"ref": "1"}}') at: 'error') at: 'tag')
]

{ #category : #tests }
ToolSessionTest >> testBoundsTheInspectedObjectsAndNeverReusesAHandle [
	"The inspected objects are bounded (ADR-021 D.3; inspectedObjectsLimit, 64): beyond the bound the least recently handed out is released — its ref answers notFound —; an object handed out again keeps its handle and becomes the most recently handed out, so it outlives those handed out after it; handles count up and are never handed out again; an immediate, nil, true and false get none."
	| session objects handles later |
	session := ToolSession on: connection.
	objects := (1 to: ToolSession inspectedObjectsLimit) asArray collect: [ :i | Array new: i ].
	handles := objects collect: [ :each | session handleFor: each ].
	self assert: (1 to: ToolSession inspectedObjectsLimit) asArray equals: handles.
	self assert: handles first equals: (session handleFor: objects first).
	self assert: objects first == session inspectedObjects last.
	later := session handleFor: OrderedCollection new.
	self assert: ToolSession inspectedObjectsLimit + 1 equals: later.
	self assert: ToolSession inspectedObjectsLimit equals: session inspectedObjects size.
	self deny: (session inspectedHandles includes: (handles at: 2)).
	self assert: (session inspectedHandles includes: handles first).
	self assert: 'notFound' equals: (((self ask: session op: 'inspect.object' ref: (handles at: 2)) at: 'error') at: 'tag').
	self assert: 'Array' equals: (((self ask: session op: 'inspect.object' ref: handles first) at: 'result') at: 'className').
	self assert: { nil. nil. nil. nil } equals: { session handleFor: 42. session handleFor: $x. session handleFor: nil. session handleFor: true }
]

{ #category : #tests }
ToolSessionTest >> testAnotherPrincipalsObjectIsNotReadable [
	"Section 28.2, 4.2, 34.1 (ADR-021 D.3): every read of the inspector runs under the session task's own authority, so an object it may not read — the retained alias of a unit an actor took (foreignAliasKeptBy:) — answers notReadable { reason OwnershipError, className } for inspect.object, inspect.fields and inspect.id, and none of its contents reaches a reply; a holder the session may read lists it as a field, readable false with printString null, and gives it a handle; diag.owner, a diagnostic that reads no contents, names the owning actor by its reference hash."
	| controls root var session var holder var fields var held var owner |
	controls := Array new: 1.
	root := self foreignAliasKeptBy: controls.
	[ session := ToolSession on: connection.
	holder := session handleFor: (ToolSessionInspectFixture holding: root).
	fields := (self ask: session op: 'inspect.fields' ref: holder) at: 'result'.
	self assert: #('held' 'count') asArray equals: (fields collect: [ :each | each at: 'name' ]).
	held := fields first.
	self assert: { 'Array'. false. nil } equals: { held at: 'className'. held at: 'readable'. held at: 'printString' }.
	self assert: (held at: 'ref') isInteger.
	#('inspect.object' 'inspect.fields' 'inspect.id') do: [ :op |
		| refusal |
		refusal := (self ask: session op: op ref: (held at: 'ref')) at: 'error'.
		self assert: { 'notReadable'. 'OwnershipError'. 'Array' }
			equals: { refusal at: 'tag'. refusal at: 'reason'. refusal at: 'className' }.
		self assert: ((refusal at: 'text') includesSubstring: 'not readable from this session') ].
	owner := (self ask: session op: 'diag.owner' ref: (held at: 'ref')) at: 'result'.
	self assert: { 'actor'. nil. (controls at: 1) reference identityHash. false }
		equals: { owner at: 'domain'. owner at: 'pid'. owner at: 'actor'. owner at: 'referenceFree' }.
	self deny: (connection sent anySatisfy: [ :text | text includesSubstring: 'toolInspectSecret' ]) ]
		ensure: [ (controls at: 1) close ]
]

{ #category : #tests }
ToolSessionTest >> testALentObjectIsNotReadableWhileItsBorrowLasts [
	"Section 4.15, 28.2 (ADR-021 D.3): an object of the session's own task that a scope's child borrows exclusively is not readable from the session while the borrow lasts — notReadable with the reason AccessSuspended, a live grant suspending the access —; diag.owner still names the task's own process as the owner; once the scope has joined, the object is readable again."
	| session region box footprint ref flag var during var owner after |
	session := ToolSession on: connection.
	region := OwnedRegion create.
	box := region allocateDuring: [ Array with: #toolLent with: 9 ].
	footprint := region registerSubregionContaining: { box }.
	ref := session handleFor: box.
	flag := SharedStorage size: 2 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [
				Processor activeProcess name: 'toolInspectBorrower'.
				flag at: 2 put: 1.
				[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ] ]
			under: (BorrowRequest exclusive: footprint).
		self waitUntil: [ (flag at: 2) = 1 ].
		during := (self ask: session op: 'inspect.object' ref: ref) at: 'error'.
		owner := (self ask: session op: 'diag.owner' ref: ref) at: 'result'.
		flag at: 1 put: 1.
		scope join ].
	self assert: { 'notReadable'. 'AccessSuspended'. 'Array' }
		equals: { during at: 'tag'. during at: 'reason'. during at: 'className' }.
	self assert: { 'process'. (RuntimeDiagnostics ownerOf: box) at: 2 } equals: { owner at: 'domain'. owner at: 'pid' }.
	after := (self ask: session op: 'inspect.object' ref: ref) at: 'result'.
	self assert: { 'Array'. 'identity' } equals: { after at: 'className'. after at: 'kind' }.
	self assert: ((after at: 'printString') includesSubstring: '#toolLent')
]

{ #category : #tests }
ToolSessionTest >> testASharedRegionsObjectIsReadable [
	"Section 4.14.5 (ADR-021 D.3): an object of a shared region is readable by every execution holding a reference to it, the session's task among them — here a collection allocated into a SharedRegion another process created —: inspect.object and inspect.fields describe it, every field readable, and diag.owner names the domain shared, without a pid or an actor."
	| session ref object fields owner |
	session := ToolSession on: connection.
	ref := (self evaluate: '[ | shared | shared := SharedRegion create. shared allocateDuring: [ OrderedCollection new add: 1; add: 2; yourself ] ] future value' in: session) at: 'object'.
	object := (self ask: session op: 'inspect.object' ref: ref) at: 'result'.
	self assert: { 'OrderedCollection'. 'identity'. 'an OrderedCollection(1 2)' }
		equals: { object at: 'className'. object at: 'kind'. object at: 'printString' }.
	fields := (self ask: session op: 'inspect.fields' ref: ref) at: 'result'.
	self assert: 3 equals: fields size.
	self assert: (fields allSatisfy: [ :each | each at: 'readable' ]).
	owner := (self ask: session op: 'diag.owner' ref: ref) at: 'result'.
	self assert: { 'shared'. nil. nil } equals: { owner at: 'domain'. owner at: 'pid'. owner at: 'actor' }
]

{ #category : #tests }
ToolSessionTest >> testMarksTheInstancesOfARetiredClass [
	"inspect.object's retired (ADR-021 C.5, D.3; section 28.6.6): a value class declared at run time (ValueClass named:fields:) and bound to its name, then a second version declared under that name and bound in its place, so the first is retired — its name is bound to another class now. An instance of the first answers retired true, one of the second false, each with its own descriptor: the fields of its version, and nominal domains that differ (section 1.7.2: every declaration receives a fresh nominal domain), which the version does not tell apart. The name is removed again."
	| name var first var second var session var old var new |
	name := ('ToolSessionRetired' , (Array new: 1) identityHash printString , 'x') asSymbol.
	[ first := ValueClass named: name fields: #(#a).
	Smalltalk at: name put: first.
	second := ValueClass named: name fields: #(#a #b).
	Smalltalk at: name put: second.
	session := ToolSession on: connection.
	old := (self ask: session op: 'inspect.object' ref: (session handleFor: (first fromFields: #(1)))) at: 'result'.
	new := (self ask: session op: 'inspect.object' ref: (session handleFor: (second fromFields: #(1 2)))) at: 'result'.
	self assert: (old at: 'retired').
	self deny: (new at: 'retired').
	self assert: { name asString. name asString } equals: { old at: 'className'. new at: 'className' }.
	self assert: #('a') asArray equals: ((old at: 'descriptor') at: 'fields').
	self assert: #('a' 'b') asArray equals: ((new at: 'descriptor') at: 'fields').
	self assert: ((old at: 'descriptor') at: 'domain') isInteger.
	self deny: ((old at: 'descriptor') at: 'domain') = ((new at: 'descriptor') at: 'domain') ]
		ensure: [ (Smalltalk includesKey: name) ifTrue: [ Smalltalk primRemoveKey: name ] ]
]

{ #category : #tests }
ToolSessionTest >> testDiagnosesTheOwnerOfAnInspectedObject [
	"diag.owner (ADR-021 D.3; section 31): a diagnostic beside the lifecycle answers of inspect.* — RuntimeDiagnostics ownerOf:'s record as { domain, pid, actor, referenceFree }, read generically: an object the session's task allocated is owned by its process (this test's, which runs the session here), a completed value has no owner and is reference-free, a class is runtime metadata; never a worker, a tag or an address."
	| session own value class ownRecord valueRecord classRecord |
	session := ToolSession on: connection.
	own := (self evaluate: 'OrderedCollection new' in: session) at: 'object'.
	value := (self evaluate: '3/4' in: session) at: 'object'.
	class := (self evaluate: 'Fraction' in: session) at: 'object'.
	ownRecord := (self ask: session op: 'diag.owner' ref: own) at: 'result'.
	valueRecord := (self ask: session op: 'diag.owner' ref: value) at: 'result'.
	classRecord := (self ask: session op: 'diag.owner' ref: class) at: 'result'.
	self assert: #('actor' 'domain' 'pid' 'referenceFree') asArray equals: (self keysOf: ownRecord).
	self assert: { 'process'. (RuntimeDiagnostics ownerOf: (Array new: 1)) at: 2. nil. false }
		equals: { ownRecord at: 'domain'. ownRecord at: 'pid'. ownRecord at: 'actor'. ownRecord at: 'referenceFree' }.
	self assert: { 'value'. nil. nil. true }
		equals: { valueRecord at: 'domain'. valueRecord at: 'pid'. valueRecord at: 'actor'. valueRecord at: 'referenceFree' }.
	self assert: 'runtime' equals: (classRecord at: 'domain')
]

{ #category : #'support - class editing' }
ToolSessionTest >> freshName: aString [
	"A class or package name no run has used: the prefix with the identity hash of a fresh object (ClassDefinitionTest's), so that every seed of a soak defines its own."
	^ (aString , (Array new: 1) identityHash printString , 'x') asSymbol
]

{ #category : #'support - class editing' }
ToolSessionTest >> header: aName keys: aString [
	"A Tonel class header naming aName with the further keys aString (', #key : value' each)."
	^ 'Class { #name : #' , aName , aString , ' }'
]

{ #category : #'support - class editing' }
ToolSessionTest >> ask: aSession op: anOperation args: aDictionary [
	"The reply aSession gives to anOperation with the arguments aDictionary, asked through its connection — the test's connection — in one step (the reply is the last frame: the session pushes events between polls, not in a step)."
	connection queue: (Json render: (Dictionary new
		at: 'id' put: 1;
		at: 'op' put: anOperation;
		at: 'args' put: aDictionary;
		yourself)).
	aSession step.
	^ connection sentObjects last
]

{ #category : #'support - class editing' }
ToolSessionTest >> args: anArray [
	"A request's arguments from { key. value. key. value ... }."
	| args |
	args := Dictionary new.
	1 to: anArray size by: 2 do: [ :index | args at: (anArray at: index) put: (anArray at: index + 1) ].
	^ args
]

{ #category : #'support - class editing' }
ToolSessionTest >> scratchPackageIn: aSession [
	"A package defined at run time through aSession's code.definePackage (ADR-021 C.6), under a fresh name and requiring Kernel-Objects; answers its name."
	| name reply |
	name := (self freshName: 'E82Package') asString.
	reply := self ask: aSession op: 'code.definePackage' args: (self args: { 'name'. name. 'requires'. #('Kernel-Objects'). 'comment'. 'A scratch package of ToolSessionTest.' }).
	self assert: name equals: ((reply at: 'result') at: 'name').
	^ name
]

{ #category : #'support - class editing' }
ToolSessionTest >> define: aHeader in: aPackageName through: aSession [
	"The class aHeader describes, defined through aSession's code.defineClass into aPackageName, without methods; answers the reply's result."
	| reply |
	reply := self ask: aSession op: 'code.defineClass' args: (self args: { 'package'. aPackageName. 'definition'. aHeader. 'comment'. 'Defined by ToolSessionTest.' }).
	self assert: (reply includesKey: 'result') description: 'not defined: ' , (Json render: reply).
	^ reply at: 'result'
]

{ #category : #'support - class editing' }
ToolSessionTest >> errorOf: aReply [
	"The error object of a reply, after asserting the reply is one."
	self assert: (aReply includesKey: 'error') description: 'expected an error, got ' , (Json render: aReply).
	^ aReply at: 'error'
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testClassifiesAHeaderWithoutEffect [
	"code.classify (ADR-021 D.1, C.4; section 28.6.1; slice WS-E8.2): the dry run of a header edit answers { kind, properties, newVersionPossible, subclasses, text, reason, objects } and changes nothing — the class's own header as code.class renders it is no change, a category of its own ordinary, an instance variable added a change of the layout with the number of objects that it would reach (section 28.3), one that takes another's place descriptor-changing with a reason and a new version possible, and a header naming another class, sent as an edit of this one, the rename it is: refused (#name) —; a header that does not read is compileFailed at its line and column, a name bound to no class notFound (a new class: code.defineClass defines it), an Extension header refused, a missing definition badRequest."
	| session package name keys definition var result var changing renamed broken kept |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'E82Classified') asString.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ]'.
	self define: (self header: name keys: keys , ', #category : ''E82''') in: package through: session.
	definition := ((self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result') at: 'definition'.
	result := (self ask: session op: 'code.classify' args: (self args: { 'definition'. definition. 'package'. package })) at: 'result'.
	self assert: #('changes' 'kind' 'newVersionPossible' 'objects' 'properties' 'reason' 'subclasses' 'text') asArray equals: (self keysOf: result).
	self assert: { 'noChange'. #() asArray. #() asArray } equals: { result at: 'kind'. result at: 'properties'. result at: 'subclasses' }.
	result := (self ask: session op: 'code.classify' args: (self args: { 'definition'. self header: name keys: keys , ', #category : ''E82-Other'''. 'package'. package })) at: 'result'.
	self assert: { 'ordinary'. #('category') asArray } equals: { result at: 'kind'. result at: 'properties' }.
	self assert: { nil. nil. nil } equals: { result at: 'reason'. result at: 'objects'. result at: 'changes' }.
	kept := { (Smalltalk at: name asSymbol) new. (Smalltalk at: name asSymbol) new }.
	changing := (self ask: session op: 'code.classify' args: (self args: { 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ], #category : ''E82''' })) at: 'result'.
	self assert: { 'layoutChanging'. #('instanceVariables') asArray. true. #() asArray. nil } equals: { changing at: 'kind'. changing at: 'properties'. changing at: 'newVersionPossible'. changing at: 'subclasses'. changing at: 'reason' }.
	RuntimeDiagnostics localSpace first ifFalse: [ self assert: (changing at: 'objects') >= kept size ].
	changing := (self ask: session op: 'code.classify' args: (self args: { 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''beta'' ], #category : ''E82''' })) at: 'result'.
	self assert: { 'refused'. #('instanceVariables') asArray. false. nil } equals: { changing at: 'kind'. changing at: 'properties'. changing at: 'newVersionPossible'. changing at: 'reason' }.
	self assert: ((changing at: 'text') includesSubstring: 'send this again with "renamed": {"alpha": "beta"}').
	self assert: { true. #('beta') asArray. false } equals: { (changing at: 'changes') at: 'open'. (changing at: 'changes') at: 'added'. (changing at: 'changes') at: 'moved' }.
	self assert: 'alpha' equals: (((changing at: 'changes') at: 'removed') first at: 'name').
	self assert: kept size equals: 2.
	renamed := (self ask: session op: 'code.classify' args: (self args: { 'definition'. self header: (self freshName: 'E82Renamed') asString keys: keys. 'class'. name })) at: 'result'.
	self assert: { 'refused'. #('name') asArray. false } equals: { renamed at: 'kind'. renamed at: 'properties'. renamed at: 'newVersionPossible' }.
	broken := self errorOf: (self ask: session op: 'code.classify' args: (self args: { 'definition'. 'Class { #name : #', name, ',
	#superclass ' })).
	self assert: 'compileFailed' equals: (broken at: 'tag').
	self assert: ((broken at: 'line') isInteger and: [ (broken at: 'column') isInteger ]).
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.classify' args: (self args: { 'definition'. self header: (self freshName: 'E82Unbound') asString keys: keys }))) at: 'tag').
	self assert: 'refused' equals: ((self errorOf: (self ask: session op: 'code.classify' args: (self args: { 'definition'. 'Extension { #name : #', name, ' }' }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.classify' args: Dictionary new)) at: 'tag').
	self assert: #(#alpha) asArray equals: ((Smalltalk at: name asSymbol) instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	self assert: #E82 equals: (Smalltalk at: name asSymbol) category
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testDefinesAPackageAndAValueClassWithItsMethods [
	"code.definePackage and code.defineClass (ADR-021 D.1, C.3, C.6; slice WS-E8.2): a package defined at run time answers { name, epoch } and is listed at once without a class (code.packages, code.classes answering []); a value class defined into it with its methods answers { name, kind, version, epoch, change, package } — value, version 1, classDefined —, its methods installed under their categories, its instances built by its class-side factory and compared by its fields; code.classes lists it, not retired and version 1, and code.class answers its version and kind."
	| session package var name var reply listed result class point entry described |
	session := ToolSession on: connection.
	name := (self freshName: 'E82Package') asString.
	reply := self ask: session op: 'code.definePackage' args: (self args: { 'name'. name. 'requires'. #('Kernel-Objects'). 'comment'. 'A package of ToolSessionTest.' }).
	self assert: #('epoch' 'name') asArray equals: (self keysOf: (reply at: 'result')).
	package := (reply at: 'result') at: 'name'.
	listed := (self ask: session op: 'code.packages' args: Dictionary new) at: 'result'.
	self assert: 0 equals: ((self entryNamed: package in: listed) at: 'classes').
	self assert: #() asArray equals: ((self ask: session op: 'code.classes' args: (self args: { 'package'. package })) at: 'result').
	name := (self freshName: 'E82Point') asString.
	reply := self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package.
		'definition'. self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], #category : ''E82'''.
		'comment'. 'A point of ToolSessionTest.'.
		'methods'. {
			self args: { 'side'. 'instance'. 'source'. 'x ^ x'. 'category'. 'accessing' }.
			self args: { 'side'. 'class'. 'source'. 'x: anX y: aY ^ self fromFields: { anX. aY }'. 'category'. 'instance creation' } } }).
	result := reply at: 'result'.
	self assert: #('change' 'epoch' 'kind' 'name' 'package' 'version') asArray equals: (self keysOf: result).
	self assert: { name. 'value'. 1. 'classDefined'. package } equals: { result at: 'name'. result at: 'kind'. result at: 'version'. result at: 'change'. result at: 'package' }.
	self assert: (result at: 'epoch') isInteger.
	class := Smalltalk at: name asSymbol.
	point := class x: 3 y: 4.
	self assert: 3 equals: point x.
	self assert: point equals: (class x: 3 y: 4).
	self assert: #accessing equals: (class >> #x) category.
	self assert: 'A point of ToolSessionTest.' equals: class comment.
	entry := self entryNamed: name in: ((self ask: session op: 'code.classes' args: (self args: { 'package'. package })) at: 'result').
	self assert: { 'value'. false. 1 } equals: { entry at: 'kind'. entry at: 'retired'. entry at: 'version' }.
	self deny: (entry includesKey: 'identityHash').
	described := (self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { false. 1. package } equals: { described at: 'retired'. described at: 'version'. described at: 'package' }
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testChangesAHeaderInPlaceOrRefusesItWithItsClassification [
	"code.defineClass of a bound name without newVersion is the header change in place (ADR-021 C.4; a ClassUpdate; slice WS-E8.2): a category and a comment change apply — change classChanged, the version kept —, the same header answers noChange, and an instance variable in another's place, of which nobody says whether it is the same, is refused before effect with the classification that decided it ({ kind: descriptorChanging, properties: [instanceVariables], newVersionPossible: true }), the class unchanged; a header change of no variables is refused with methods, and one naming another package than the class's while its header does not is a badRequest."
	| session package name keys var result var refusal classification class |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'E82Header') asString.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ]'.
	self define: (self header: name keys: keys , ', #category : ''E82''') in: package through: session.
	class := Smalltalk at: name asSymbol.
	result := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys , ', #category : ''E82-Edited'''. 'comment'. 'Edited by ToolSessionTest.' })) at: 'result'.
	self assert: { 'classChanged'. 1. 'identity' } equals: { result at: 'change'. result at: 'version'. result at: 'kind' }.
	self assert: class == (Smalltalk at: name asSymbol).
	self assert: #'E82-Edited' equals: class category.
	self assert: 'Edited by ToolSessionTest.' equals: class comment.
	result := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys , ', #category : ''E82-Edited''' })) at: 'result'.
	self assert: 'noChange' equals: (result at: 'change').
	refusal := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''beta'' ], #category : ''E82-Edited''' })).
	self assert: 'refused' equals: (refusal at: 'tag').
	self assert: #('instanceVariables') asArray equals: (refusal at: 'properties').
	classification := refusal at: 'classification'.
	self assert: { 'refused'. #('instanceVariables') asArray. false. #() asArray } equals: { classification at: 'kind'. classification at: 'properties'. classification at: 'newVersionPossible'. classification at: 'subclasses' }.
	self assert: #(#alpha) asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	self assert: class == (Smalltalk at: name asSymbol).
	refusal := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: name keys: keys , ', #category : ''E82-Edited'''.
		'methods'. { self args: { 'side'. 'instance'. 'source'. 'alpha ^ alpha'. 'category'. 'accessing' } } })).
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'renamed'. 'beta' }))) at: 'tag').
	self assert: { 'refused'. #('methods') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	refusal := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: name keys: keys. 'methods'. { self args: { 'source'. 'alpha ^ alpha'. 'className'. name } } })).
	self assert: { 'badRequest'. true } equals: { refusal at: 'tag'. (refusal at: 'text') includesSubstring: 'and no ''className''' }.
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. 'Web-Tools'. 'definition'. self header: name keys: keys , ', #category : ''E82-Edited''' }))) at: 'tag').
	result := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''gamma'', ''beta'' ], #category : ''E82-Edited'''. 'renamed'. self args: { 'alpha'. 'beta' } })) at: 'result'.
	self assert: { 'classChanged'. 1. #('gamma') asArray. 0 } equals: { result at: 'change'. result at: 'version'. result at: 'variables'. result at: 'objects' }.
	self assert: #(#gamma #beta) asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAMethodThatComesAlongReplacesNoNewerOne [
	"ADR-035 K.3, §28.3: a method that code.defineClass brings names as its base the source that the person saw. Where
	somebody else saved it meanwhile nothing changes, and stale has theirs, or that it is gone; on the base of now
	it is taken. What goes with a variable is refused by its number, with the classification, where the request
	says less."
	| session package name class kept define var error |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'E82Along') asString.
	self define: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'', ''limit'' ], #category : ''E82''') in: package through: session.
	class := Smalltalk at: name asSymbol.
	kept := class new instVarNamed: #limit put: 1; yourself.
	self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'fee ^ limit'. 'category'. 'accessing' }).
	define := [ :source :base :removed |
		self ask: session op: 'code.defineClass' args: (self args: {
			'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'' ], #category : ''E82'''.
			'methods'. { self args: { 'side'. 'instance'. 'source'. source. 'category'. 'accessing'. 'base'. base } }. 'removed'. removed }) ].
	self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'fee ^ limit + 1'. 'category'. 'money' }).
	error := self errorOf: (define value: 'fee ^ 2' value: 'fee ^ limit' value: (self args: { 'limit'. 1 })).
	self assert: 'stale' equals: (error at: 'tag').
	self assert: { { name. 'instance'. 'fee'. 'fee ^ limit + 1'. 'money' } } equals: ((error at: 'methods') collect: [ :each | #('class' 'side' 'selector' 'source' 'category') collect: [ :key | each at: key ] ]) asArray.
	self assert: { 2. 'fee ^ limit + 1' } equals: { class instSize. (class >> #fee) sourceCode }.
	error := self errorOf: (define value: 'fee ^ 2' value: 'gone ^ limit' value: (self args: { 'limit'. 1 })).
	self assert: { 'stale'. nil } equals: { error at: 'tag'. (error at: 'methods') first at: 'source' }.
	error := self errorOf: (define value: 'fee ^ 2' value: 'fee ^ limit + 1' value: nil).
	self assert: { 'refused'. 'layoutChanging' } equals: { error at: 'tag'. (error at: 'classification') at: 'kind' }.
	self assert: 1 equals: ((((error at: 'classification') at: 'changes') at: 'removed') first at: 'objects').
	self assert: 'badRequest' equals: ((self errorOf: (define value: 'fee ^ 2' value: 7 value: nil)) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (define value: 'fee ^ 2' value: nil value: (self args: { 'limit'. 'all' }))) at: 'tag').
	self assert: 2 equals: class instSize.
	self assert: 'classChanged' equals: (((define value: 'fee ^ 2' value: 'fee ^ limit + 1' value: (self args: { 'limit'. 1 })) at: 'result') at: 'change').
	self assert: { 1. 2 } equals: { class instSize. kept fee }
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testCreatesANewVersionAndListsTheRetiredOne [
	"code.defineClass with newVersion (ADR-021 C.5, D.1, D.9; section 28.6.2, 28.6.6, 1.10; slice WS-E8.2): a value class whose #fields change gets a new version — change classVersioned, version 2 —, its method recompiled from its source; the old class is retired, its instances keeping their class, fields and descriptor. code.classes lists both under the name — the bound version 2 first, then version 1 retired with its identityHash —, code.class and code.protocols reach the retired one through that hash, and a save addressed to it is refused (read-only: properties retired); inspect.object marks an old instance retired and tells the two descriptors apart by their nominal domains."
	| session package name keys old result entries retired described protocols refusal oldView newView |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'E82Money') asString.
	keys := ', #superclass : #ValueObject, #kind : #value, #category : ''E82'''.
	self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: name keys: keys , ', #fields : [ #amount ]'. 'comment'. 'Money of ToolSessionTest.'.
		'methods'. { self args: { 'side'. 'instance'. 'source'. 'amount ^ amount'. 'category'. 'accessing' } } }).
	old := (Smalltalk at: name asSymbol) fromFields: #(5).
	result := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys , ', #fields : [ #amount, #currency ]'. 'comment'. 'Money of ToolSessionTest, version 2.'. 'newVersion'. true })) at: 'result'.
	self assert: { 'classVersioned'. 2. 'value'. name } equals: { result at: 'change'. result at: 'version'. result at: 'kind'. result at: 'name' }.
	self deny: old class == (Smalltalk at: name asSymbol).
	self assert: 5 equals: old amount.
	self assert: 7 equals: ((Smalltalk at: name asSymbol) fromFields: #(7 #chf)) amount.
	entries := ((self ask: session op: 'code.classes' args: (self args: { 'package'. package })) at: 'result') select: [ :each | (each at: 'name') = name ].
	self assert: 2 equals: entries size.
	self assert: { false. 2 } equals: { entries first at: 'retired'. entries first at: 'version' }.
	retired := entries last.
	self assert: { true. 1. old class identityHash } equals: { retired at: 'retired'. retired at: 'version'. retired at: 'identityHash' }.
	described := (self ask: session op: 'code.class' args: (self args: { 'name'. name. 'identityHash'. retired at: 'identityHash' })) at: 'result'.
	self assert: { true. 1 } equals: { described at: 'retired'. described at: 'version' }.
	self assert: ((described at: 'definition') includesSubstring: '#fields : [ #amount ]').
	protocols := (self ask: session op: 'code.protocols' args: (self args: { 'class'. name. 'side'. 'instance'. 'identityHash'. retired at: 'identityHash' })) at: 'result'.
	self assert: (((self entryNamed: 'accessing' in: protocols) at: 'selectors') includes: 'amount').
	refusal := self errorOf: (self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'amount ^ 0'. 'identityHash'. retired at: 'identityHash' })).
	self assert: { 'refused'. #('retired') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	self assert: 5 equals: old amount.
	oldView := (self ask: session op: 'inspect.object' ref: (session handleFor: old)) at: 'result'.
	newView := (self ask: session op: 'inspect.object' ref: (session handleFor: ((Smalltalk at: name asSymbol) fromFields: #(1 #chf)))) at: 'result'.
	self assert: { true. false } equals: { oldView at: 'retired'. newView at: 'retired' }.
	self assert: #('amount') asArray equals: ((oldView at: 'descriptor') at: 'fields').
	self assert: #('amount' 'currency') asArray equals: ((newView at: 'descriptor') at: 'fields').
	self deny: ((oldView at: 'descriptor') at: 'domain') = ((newView at: 'descriptor') at: 'domain')
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAListingVisitsTheLiveClassesAloneHoweverManyRetiredVersions [
	"Slice WS-K46 (ADR-021 C.5's amendment; WS-SL1's finding: code.classes of a package walked every linked class and read every retired version, asking the manager its version, so that a long session that redefines classes made its own package's listing slower and slower). A package with two live classes and ten retired versions — eight versions a new one replaced, two removed classes of one name — is listed by code.classes as C.5 lists it, the bound version first under its name, then the retired ones, the latest first, each with its version, mark and identityHash; but the listing reads its two live classes alone (ToolSessionCountingFixture): the ten retired versions' entries come from their rows in PackageManager's retired index, read once, when each was retired, and not again (retiredRowsRead unchanged), no linked class is walked, and the index, maintained in place at every change the manager made, is not built again (retiredIndexBuilds unchanged). code.packages counts the twelve without a visit either. The retired versions stay linked, reachable where C.5 has them. A class removed behind the manager's back, by Smalltalk removeKey:, is found retired by the next listing, whose walk builds the index once again and whose listing reads the package's eleven retired rows, and the listing after it walks and reads nothing."
	| session counting package listed kept other foreign var reply var entries var builds var reads var bound |
	session := ToolSession on: connection.
	counting := ToolSessionCountingFixture on: connection.
	package := self scratchPackageIn: session.
	listed := (self freshName: 'K46Listed') asString.
	kept := (self freshName: 'K46Kept') asString.
	other := (self freshName: 'K46Other') asString.
	foreign := (self freshName: 'K46Foreign') asString.
	[ "The first listing builds the index unless one is exact; every change below is the manager's."
	self ask: session op: 'code.classes' args: (self args: { 'package'. package }).
	self define: (self header: kept keys: ', #superclass : #IdentityObject, #category : ''' , package , '''') in: package through: session.
	self define: (self header: listed keys: ', #superclass : #IdentityObject, #instVars : [ ''v0'' ], #category : ''' , package , '''') in: package through: session.
	1 to: 8 do: [ :index |
		reply := self ask: session op: 'code.defineClass' args: (self args: {
			'package'. package. 'newVersion'. true. 'comment'. 'Defined by ToolSessionTest.'.
			'definition'. (self header: listed keys: ', #superclass : #IdentityObject, #instVars : [ ''v' , index printString , ''' ], #category : ''' , package , '''') }).
		self assert: index + 1 equals: ((reply at: 'result') at: 'version') ].
	2 timesRepeat: [
		self define: (self header: other keys: ', #superclass : #IdentityObject, #category : ''' , package , '''') in: package through: session.
		reply := self ask: session op: 'code.removeClass' args: (self args: { 'name'. other }).
		self assert: (reply includesKey: 'result') description: (Json render: reply) ].
	builds := PackageManager retiredIndexBuilds.
	reads := PackageManager retiredRowsRead.
	entries := (self ask: counting op: 'code.classes' args: (self args: { 'package'. package })) at: 'result'.
	self assert: { kept. listed. listed. listed. listed. listed. listed. listed. listed. listed. other. other } equals: (entries collect: [ :each | each at: 'name' ]) asArray.
	self assert: #(1 9 8 7 6 5 4 3 2 1 1 1) asArray equals: (entries collect: [ :each | each at: 'version' ]) asArray.
	self assert: #(false false true true true true true true true true true true) asArray equals: (entries collect: [ :each | each at: 'retired' ]) asArray.
	self assert: ((entries copyFrom: 3 to: 12) allSatisfy: [ :each | (each at: 'identityHash') isInteger and: [ (each at: 'superclass') = 'IdentityObject' and: [ (each at: 'kind') = 'identity' and: [ (each at: 'category') = package ] ] ] ]).
	self assert: ((entries copyFrom: 1 to: 2) allSatisfy: [ :each | (each includesKey: 'identityHash') not ]).
	bound := { Smalltalk at: kept asSymbol. Smalltalk at: listed asSymbol }.
	self assert: 2 equals: counting read size.
	self assert: (bound allSatisfy: [ :each | counting read anySatisfy: [ :one | one == each ] ]).
	self assert: { 10. 0 } equals: { counting rows. counting walks }.
	self assert: builds equals: PackageManager retiredIndexBuilds.
	reply := (self ask: counting op: 'code.packages' args: (self args: { })) at: 'result'.
	self assert: 12 equals: ((self entryNamed: package in: reply) at: 'classes').
	self assert: { 2. 10. 0 } equals: { counting read size. counting rows. counting walks }.
	self assert: { builds. reads } equals: { PackageManager retiredIndexBuilds. PackageManager retiredRowsRead }.
	self assert: 9 equals: ((Behavior subclassesOf: IdentityObject) select: [ :each | (Behavior nameOf: each) == listed asSymbol ]) size.
	"Behind the manager's back: the next listing walks once, the one after it not."
	self define: (self header: foreign keys: ', #superclass : #IdentityObject, #category : ''' , package , '''') in: package through: session.
	Smalltalk removeKey: foreign asSymbol.
	counting forget.
	entries := (self ask: counting op: 'code.classes' args: (self args: { 'package'. package })) at: 'result'.
	self assert: { true. 1 } equals: { (self entryNamed: foreign in: entries) at: 'retired'. (self entryNamed: foreign in: entries) at: 'version' }.
	self assert: { 2. 11. 0 } equals: { counting read size. counting rows. counting walks }.
	self assert: builds + 1 equals: PackageManager retiredIndexBuilds.
	"The walk entered the package's eleven retired classes, whose rows that listing read; the next listing reads none and walks no more (the review of slice WS-K46)."
	self assert: reads + 11 equals: PackageManager retiredRowsRead.
	self ask: counting op: 'code.classes' args: (self args: { 'package'. package }).
	self assert: { builds + 1. reads + 11 } equals: { PackageManager retiredIndexBuilds. PackageManager retiredRowsRead } ]
		ensure: [
			{ kept. listed. other. foreign } do: [ :each |
				(Smalltalk includesKey: each asSymbol) ifTrue: [ self ask: session op: 'code.removeClass' args: (self args: { 'name'. each }) ] ].
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testTheRetiredIndexAnswersWhatAWalkOfTheLinkedClassesFinds [
	"The review of slice WS-K46 (its identity check, made a test; ADR-021 C.5's amendment): after every step, PackageManager classesOfPackage: and packageCensus answer what a walk of the linked classes finds (assertTheRetiredIndexIsAWalk:): the census for every package — the classes declared at run time without one, nil, among them — its counts of classes bound to their names and retired ones; and for the test's package and nil the classes themselves, the same objects, the live classes' versions and every retired row's fields. The steps are the manager's and behind its back alike: a definition, two new versions, the first version bound again by hand, a removal through the manager, a definition again, a removal by Smalltalk removeKey:, the package removed and defined again, a value class declared without a package (ValueClass named:), bound by hand and declared again under its name."
	| package name valueName header var first |
	package := self freshName: 'K46Same'.
	name := self freshName: 'K46SameThing'.
	valueName := self freshName: 'K46SameValue'.
	header := [ :vars | 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ' , vars , ' ], #category : ''K46Same'' }' ].
	[ self assertTheRetiredIndexIsAWalk: #fresh among: { package. nil }.
	PackageManager apply: (PackageDefinition name: package requires: #() comment: nil).
	PackageManager apply: (ClassSave package: package definition: (header value: '''a''') comment: nil newVersion: false methods: #()).
	first := Smalltalk at: name.
	PackageManager apply: (ClassSave package: package definition: (header value: '''a'', ''b''') comment: nil newVersion: true methods: #()).
	PackageManager apply: (ClassSave package: package definition: (header value: '''a'', ''b'', ''c''') comment: nil newVersion: true methods: #()).
	self assertTheRetiredIndexIsAWalk: #versioned among: { package. nil }.
	Smalltalk at: name put: first.
	self assertTheRetiredIndexIsAWalk: #rebound among: { package. nil }.
	self assert: #classRemoved equals: (PackageManager apply: (ClassRemoval className: name)) kind.
	PackageManager apply: (ClassSave package: package definition: (header value: '''d''') comment: nil newVersion: false methods: #()).
	self assertTheRetiredIndexIsAWalk: #again among: { package. nil }.
	Smalltalk removeKey: name.
	self assertTheRetiredIndexIsAWalk: #behind among: { package. nil }.
	PackageManager apply: (PackageRemoval name: package).
	PackageManager apply: (PackageDefinition name: package requires: #() comment: nil).
	self assertTheRetiredIndexIsAWalk: #packageAgain among: { package. nil }.
	first := ValueClass named: valueName fields: #(#a #b).
	self assertTheRetiredIndexIsAWalk: #declared among: { package. nil }.
	Smalltalk at: valueName put: first.
	self assertTheRetiredIndexIsAWalk: #declaredBound among: { package. nil }.
	ValueClass named: valueName fields: #(#a #b #c).
	self assertTheRetiredIndexIsAWalk: #declaredAgain among: { package. nil } ]
		ensure: [
			{ name. valueName } do: [ :each | (Smalltalk includesKey: each) ifTrue: [ Smalltalk removeKey: each ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> assertTheRetiredIndexIsAWalk: aStep among: somePackages [
	"PackageManager packageCensus and classesOfPackage: against a walk of the linked classes (Behavior withAllSubclassesOf: Object) at aStep: every package's counts of live and retired classes, and for somePackages the classes themselves, the same objects, the live classes' versions and every retired row's fields (the review of slice WS-K46)."
	| byPackage census |
	byPackage := IdentityDictionary new.
	(Behavior withAllSubclassesOf: Object) do: [ :each | | package |
		package := Behavior packageOf: each.
		(byPackage at: package ifAbsent: [ byPackage at: package put: OrderedCollection new ]) add: each ].
	PackageManager packageNames do: [ :each | byPackage at: each ifAbsent: [ byPackage at: each put: OrderedCollection new ] ].
	census := PackageManager packageCensus.
	byPackage keysAndValuesDo: [ :package :classes | | live retired row |
		live := classes reject: [ :each | PackageManager isRetired: each ].
		retired := classes select: [ :each | PackageManager isRetired: each ].
		row := census detect: [ :each | (each at: 1) == package ] ifNone: [ nil ].
		row == nil
			ifTrue: [ self assert: classes isEmpty description: aStep , ': no census row of ' , package printString ]
			ifFalse: [ self assert: { live size. retired size } equals: { row at: 2. row at: 3 } for: aStep , ' ' , package printString ].
		(somePackages anySatisfy: [ :each | each == package ]) ifTrue: [ | answer |
			answer := PackageManager classesOfPackage: package.
			self assert: (self classes: live are: ((answer at: 2) collect: [ :each | each at: 1 ])) description: aStep , ': the live classes of ' , package printString.
			self assert: (self classes: retired are: ((answer at: 3) collect: [ :each | each at: 1 ])) description: aStep , ': the retired classes of ' , package printString.
			(answer at: 2) do: [ :each |
				self assert: (each at: 2) = (PackageManager versionOf: (each at: 1)) description: aStep , ': a live version of ' , package printString ].
			(answer at: 3) do: [ :each | | class |
				class := each at: 1.
				self assert: ((each at: 2) == (Behavior nameOf: class) asSymbol and: [ (each at: 3) == (Behavior superclassOf: class) and: [ (each at: 4) == (PackageManager kindOf: class) and: [ (each at: 5) = (Behavior categoryOf: class) and: [ (each at: 6) = (PackageManager versionOf: class) and: [ (each at: 7) = class identityHash ] ] ] ] ]) description: aStep , ': a retired row of ' , package printString ] ] ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> classes: someClasses are: otherClasses [
	"Whether the two collections hold the same classes, by identity, each once."
	^ someClasses size = otherClasses size and: [ someClasses allSatisfy: [ :each | otherClasses anySatisfy: [ :one | one == each ] ] ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testRefusesANewVersionOfAClassWithSubclassesNamingThem [
	"D37 question 12 (ADR-021 C.5; slice WS-E8.2): a class with subclasses gets no new version — code.classify says so (newVersionPossible false, the subclasses named), code.defineClass with newVersion is refused naming them as its properties, with the classification —, and code.removeClass refuses the class while a subclass is bound, naming it; nothing changes."
	| session package parent child classification refusal removal class |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	parent := (self freshName: 'E82Parent') asString.
	child := (self freshName: 'E82Child') asString.
	self define: (self header: parent keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ]') in: package through: session.
	self define: (self header: child keys: ', #superclass : #' , parent) in: package through: session.
	class := Smalltalk at: parent asSymbol.
	classification := (self ask: session op: 'code.classify' args: (self args: { 'definition'. self header: parent keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ], #classInstVars : [ ''count'' ]' })) at: 'result'.
	self assert: { 'descriptorChanging'. false. { child } } equals: { classification at: 'kind'. classification at: 'newVersionPossible'. classification at: 'subclasses' }.
	self assert: ((classification at: 'text') includesSubstring: child).
	refusal := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: parent keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'', ''beta'' ]'. 'newVersion'. true })).
	self assert: { 'refused'. { child } } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	self assert: { child } equals: ((refusal at: 'classification') at: 'subclasses').
	removal := self errorOf: (self ask: session op: 'code.removeClass' args: (self args: { 'name'. parent })).
	self assert: { 'refused'. { child } } equals: { removal at: 'tag'. removal at: 'properties' }.
	self assert: class == (Smalltalk at: parent asSymbol).
	self assert: #(#alpha) asArray equals: (class instanceVariableNames collect: [ :each | each asSymbol ]) asArray
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testRefusesClassChangesBeforeEffect [
	"Every refusal of code.defineClass and code.removeClass comes before any effect (ADR-021 D.2; slice WS-E8.2), on D.1's tags: a class into a kernel package refused (#package), into an unknown package or under an unknown superclass notFound, a method that does not compile compileFailed listing it (no line or column of its own), a protected selector of a value class refused (ProtectedSemanticsError, section 1.10), an Extension header refused, a header that does not read compileFailed at its line and column, a new version of a name bound to no class notFound; a kernel class's removal refused (#package), an unknown one notFound; the badRequests of mistyped arguments. No name is bound by any of them."
	| session package names var refusal broken |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	names := (1 to: 6) collect: [ :each | (self freshName: 'E82Refused', each printString) asString ].
	refusal := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. 'Kernel-Objects'. 'definition'. self header: (names at: 1) keys: ', #superclass : #IdentityObject' })).
	self assert: { 'refused'. #('package') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. (self freshName: 'E82NoPackage') asString. 'definition'. self header: (names at: 1) keys: ', #superclass : #IdentityObject' }))) at: 'tag').
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: (names at: 2) keys: ', #superclass : #NoSuchClassAnywhere' }))) at: 'tag').
	refusal := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: (names at: 3) keys: ', #superclass : #IdentityObject'.
		'methods'. { self args: { 'side'. 'instance'. 'source'. 'broken ^ bar baz'. 'category'. 'checks' } } })).
	self assert: { 'compileFailed'. nil. nil } equals: { refusal at: 'tag'. refusal at: 'line'. refusal at: 'column' }.
	self assert: ((refusal at: 'text') includesSubstring: 'broken').
	refusal := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: (names at: 4) keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #v ]'.
		'methods'. { self args: { 'side'. 'instance'. 'source'. '= other ^ true'. 'category'. 'comparing' } } })).
	self assert: { 'refused'. 'ProtectedSemanticsError'. #('=') asArray } equals: { refusal at: 'tag'. refusal at: 'reason'. refusal at: 'properties' }.
	self assert: 'refused' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. 'Extension { #name : #', (names at: 5), ' }' }))) at: 'tag').
	broken := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. 'Class { #name : #', (names at: 5), ' #superclass : #IdentityObject }' })).
	self assert: 'compileFailed' equals: (broken at: 'tag').
	self assert: ((broken at: 'line') isInteger and: [ (broken at: 'column') isInteger ]).
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: (names at: 6) keys: ', #superclass : #IdentityObject'. 'newVersion'. true }))) at: 'tag').
	refusal := self errorOf: (self ask: session op: 'code.removeClass' args: (self args: { 'name'. 'OrderedCollection' })).
	self assert: { 'refused'. #('package') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.removeClass' args: (self args: { 'name'. (self freshName: 'E82Unbound') asString }))) at: 'tag').
	#( #('package' 7) #('newVersion' 'yes') #('methods' 'none') #('comment' 3) ) do: [ :pair |
		| args |
		args := self args: { 'package'. package. 'definition'. self header: (names at: 6) keys: ', #superclass : #IdentityObject' }.
		args at: (pair at: 1) put: (pair at: 2).
		self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: args)) at: 'tag') ].
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.removeClass' args: Dictionary new)) at: 'tag').
	self assert: (names noneSatisfy: [ :each | Smalltalk includesKey: each asSymbol ])
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testRemovesAClassWhichStaysListedRetired [
	"code.removeClass { name } → { epoch, retiredReferences } (ADR-021 C.6, D.1; section 28.6.6; slice WS-E8.2; retiredReferences since slice WS-K43, none here): the name unbound, the class retired — still linked, listed by code.classes as retired with its identityHash, an instance of it keeping its class, its methods read-only: a save its name addresses (the class enumeration still finds it) is refused (retired) —; a second removal notFound."
	| session package name instance removed entry refusal |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'E82Removed') asString.
	self define: (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ]') in: package through: session.
	instance := (Smalltalk at: name asSymbol) new.
	removed := (self ask: session op: 'code.removeClass' args: (self args: { 'name'. name })) at: 'result'.
	self assert: #('epoch' 'retiredReferences') asArray equals: (self keysOf: removed).
	self assert: (removed at: 'epoch') isInteger.
	self assert: 0 equals: (removed at: 'retiredReferences').
	self deny: (Smalltalk includesKey: name asSymbol).
	self assert: name equals: instance class name asString.
	entry := self entryNamed: name in: ((self ask: session op: 'code.classes' args: (self args: { 'package'. package })) at: 'result').
	self assert: { true. 1. instance class identityHash } equals: { entry at: 'retired'. entry at: 'version'. entry at: 'identityHash' }.
	refusal := self errorOf: (self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'alpha ^ alpha'. 'category'. 'accessing' })).
	self assert: { 'refused'. #('retired') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	self deny: (instance class includesSelector: #alpha).
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }))) at: 'tag')
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testDefinesAndRemovesAPackage [
	"code.definePackage and code.removePackage (ADR-021 C.6, D.1; slice WS-E8.2): a package defined answers { name, epoch } and is listed; a name already defined, or a requirement no package meets, is refused before effect; a package with a class is refused until the class is removed; removed, the package answers { name, epoch } and is listed no more — code.classes notFound, though its retired class stays linked —; a second removal notFound; the badRequests of mistyped arguments."
	| session package class refusal removed |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	self assert: 'refused' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package }))) at: 'tag').
	self assert: 'refused' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. (self freshName: 'E82Package') asString. 'requires'. #('No-Such-Package') }))) at: 'tag').
	class := (self freshName: 'E82Packaged') asString.
	self define: (self header: class keys: ', #superclass : #IdentityObject') in: package through: session.
	refusal := self errorOf: (self ask: session op: 'code.removePackage' args: (self args: { 'name'. package })).
	self assert: 'refused' equals: (refusal at: 'tag').
	self assert: (Smalltalk includesKey: class asSymbol).
	self ask: session op: 'code.removeClass' args: (self args: { 'name'. class }).
	removed := (self ask: session op: 'code.removePackage' args: (self args: { 'name'. package })) at: 'result'.
	self assert: { #('epoch' 'name') asArray. package } equals: { self keysOf: removed. removed at: 'name' }.
	self assert: (self entryNamed: package in: ((self ask: session op: 'code.packages' args: Dictionary new) at: 'result')) isNil.
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.classes' args: (self args: { 'package'. package }))) at: 'tag').
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. 'E82Mistyped'. 'requires'. 'Kernel-Objects' }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: Dictionary new)) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.removePackage' args: Dictionary new)) at: 'tag')
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testRedefinesAPackagesRequirementsAndComment [
	"Slice WS-K42 (ADR-035 K.4 item 3; ADR-021 C.6): code.definePackage with redefine true redefines a package the registry holds — the comment alone, its requirements kept; the requirements alone, its comment kept; the comment removed with null —, each answering { name, epoch, change } with packageChanged and its package.st written, named under written; the same record again is noChange, nothing written. Refused before effect, the record as it was: notFound for a package the registry does not hold, an unknown requirement, a requirement cycle (named), inside a transaction (TransactionEffectError); badRequest for a mistyped redefine or requires. Without redefine a name the registry holds stays refused, so that the browser's New package… never redefines one."
	| files session package other path var reply var refusal var record |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	path := '/sources/', package, '/package.st'.
	reply := (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'comment'. 'Redefined by ToolSessionTest.' })) at: 'result'.
	self assert: { package. 'packageChanged'. { package, '/package.st' } } equals: { reply at: 'name'. reply at: 'change'. reply at: 'written' }.
	self assert: (reply at: 'epoch') isInteger.
	self assert: ((files textAt: path) beginsWith: '"Redefined by ToolSessionTest."').
	self assert: ((files textAt: path) includesSubstring: '#requires : [ #''Kernel-Objects'' ]').
	reply := (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'requires'. #('Kernel-Objects' 'Kernel-Collections') })) at: 'result'.
	self assert: 'packageChanged' equals: (reply at: 'change').
	self assert: ((files textAt: path) includesSubstring: '#requires : [ #''Kernel-Objects'', #''Kernel-Collections'' ]').
	self assert: ((files textAt: path) beginsWith: '"Redefined by ToolSessionTest."').
	record := PackageManager packageNamed: package asSymbol.
	self assert: { #(#'Kernel-Objects' #'Kernel-Collections') asArray. 'Redefined by ToolSessionTest.'. #immutable } equals: { record requires asArray. record comment. record temporaries }.
	reply := (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'requires'. #('Kernel-Objects' 'Kernel-Collections'). 'comment'. 'Redefined by ToolSessionTest.' })) at: 'result'.
	self assert: 'noChange' equals: (reply at: 'change').
	self deny: (reply includesKey: 'written').
	reply := (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'comment'. nil })) at: 'result'.
	self assert: 'packageChanged' equals: (reply at: 'change').
	self assert: (PackageManager packageNamed: package asSymbol) comment isNil.
	self assert: ((files textAt: path) beginsWith: 'Package {').
	"The refusals, each before effect."
	other := (self freshName: 'K42Requiring') asString.
	self ask: session op: 'code.definePackage' args: (self args: { 'name'. other. 'requires'. { package } }).
	refusal := self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'requires'. { 'Kernel-Objects'. other } })).
	self assert: 'refused' equals: (refusal at: 'tag').
	self assert: ((refusal at: 'text') includesSubstring: package, ' requires ', other, ', which requires ', package).
	refusal := self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'requires'. #('No-Such-Package') })).
	self assert: 'refused' equals: (refusal at: 'tag').
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. (self freshName: 'K42Absent') asString. 'redefine'. true }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. 'yes' }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'requires'. 'Kernel-Objects' }))) at: 'tag').
	self assert: 'refused' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'comment'. 'Not redefined.' }))) at: 'tag').
	connection queue: (Json render: (Dictionary new at: 'id' put: 1; at: 'op' put: 'code.definePackage'; at: 'args' put: (self args: { 'name'. package. 'redefine'. true. 'comment'. 'In a transaction.' }); yourself)).
	Transaction atomic: [ session step ].
	refusal := self errorOf: connection sentObjects last.
	self assert: { 'refused'. 'TransactionEffectError' } equals: { refusal at: 'tag'. refusal at: 'reason' }.
	record := PackageManager packageNamed: package asSymbol.
	self assert: { #(#'Kernel-Objects' #'Kernel-Collections') asArray. nil } equals: { record requires asArray. record comment }.
	self ask: session op: 'code.removePackage' args: (self args: { 'name'. other }).
	self ask: session op: 'code.removePackage' args: (self args: { 'name'. package })
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAPackageFormReadsTheRecordAndAStaleBaseIsRefusedWithTheirs [
	"Slice WS-K45 (the browser's Edit package…; ADR-035 K.3): code.package answers the record the form fills from — requires, comment, the policies, the classes, kernel false without a project — and its state; code.definePackage with redefine and that base redefines the package; a base the record no longer has — another writer's comment since — is refused stale with theirs, the record now, nothing changed; a base whose requirements and comment match but whose state the manager's turn finds changed is refused stale there; a package removed since is stale { removed: true }; a mistyped base is badRequest; a package the registry does not hold is notFound for code.package."
	| files session package var record var base var reply var error |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	[ record := (self ask: session op: 'code.package' args: (self args: { 'name'. package })) at: 'result'.
	self assert: { package. #('Kernel-Objects') asArray. 'A scratch package of ToolSessionTest.'. 'immutable'. 'immutable'. 0. false }
		equals: { record at: 'name'. (record at: 'requires') asArray. record at: 'comment'. record at: 'temporaries'. record at: 'classVariables'. record at: 'classes'. record at: 'kernel' }.
	self assert: (record at: 'state') equals: (PackageManager stateTextOf: 'package ', package).
	self deny: (record includesKey: 'kernelText').
	base := self args: { 'requires'. record at: 'requires'. 'comment'. record at: 'comment'. 'state'. record at: 'state' }.
	reply := (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'base'. base. 'requires'. #('Kernel-Objects' 'Kernel-Collections'). 'comment'. 'Edited in the form.' })) at: 'result'.
	self assert: { 'packageChanged'. { package, '/package.st' } } equals: { reply at: 'change'. reply at: 'written' }.
	self assert: 'Edited in the form.' equals: (PackageManager packageNamed: package asSymbol) comment.
	"The same base again: the record changed since — this tab's own save is another version now."
	error := self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'base'. base. 'comment'. 'Over a stale base.' })).
	self assert: 'stale' equals: (error at: 'tag').
	self assert: #('Kernel-Objects' 'Kernel-Collections') asArray equals: (error at: 'requires') asArray.
	self assert: 'Edited in the form.' equals: (error at: 'comment').
	self assert: (error at: 'state') equals: (PackageManager stateTextOf: 'package ', package).
	self assert: ((error at: 'text') includesSubstring: 'changed in the image since the form loaded it').
	self assert: 'Edited in the form.' equals: (PackageManager packageNamed: package asSymbol) comment.
	"Theirs taken as the base: Keep mine saves."
	base := self args: { 'requires'. error at: 'requires'. 'comment'. error at: 'comment'. 'state'. error at: 'state' }.
	reply := (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'base'. base. 'comment'. 'Kept over theirs.' })) at: 'result'.
	self assert: 'packageChanged' equals: (reply at: 'change').
	"The record matches, the state does not: the manager's turn refuses it (a change between the session's comparison and the turn)."
	record := (self ask: session op: 'code.package' args: (self args: { 'name'. package })) at: 'result'.
	base := self args: { 'requires'. record at: 'requires'. 'comment'. record at: 'comment'. 'state'. 'state:(#package #Other)' }.
	error := self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'base'. base. 'comment'. 'Not taken.' })).
	self assert: 'stale' equals: (error at: 'tag').
	self assert: 'Kept over theirs.' equals: (PackageManager packageNamed: package asSymbol) comment.
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'base'. 'yesterday' }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'base'. (self args: { 'requires'. 'Kernel-Objects' }) }))) at: 'tag').
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.package' args: (self args: { 'name'. (self freshName: 'K45Absent') asString }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.package' args: Dictionary new)) at: 'tag').
	self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }).
	error := self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'base'. base. 'comment'. 'Gone.' })).
	self assert: { 'stale'. true } equals: { error at: 'tag'. error at: 'removed' }.
	self assert: (PackageManager packageNamed: package asSymbol) isNil ]
		ensure: [ PackageManager apply: (PackageRemoval name: package asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - project' }
ToolSessionTest >> testUnderAProjectTheKernelsPackagesAreMarkedForTheForm [
	"Slice WS-K45 (B.5): under a project code.packages marks every package of the kernel (kernel true) and the application's not, and code.package says the same with the refusal a redefinition would meet, so that the page's Edit package… is disabled with its reason; without a project no entry carries the mark."
	| files session var listed record |
	files := RecordingFiles new.
	session := self projectSessionOver: files.
	listed := (self ask: session op: 'code.packages' args: Dictionary new) at: 'result'.
	self assert: true equals: ((self entryNamed: 'Kernel-Objects' in: listed) at: 'kernel').
	self assert: false equals: ((self entryNamed: 'Web-Tools' in: listed) at: 'kernel').
	record := (self ask: session op: 'code.package' args: (self args: { 'name'. 'Kernel-Objects' })) at: 'result'.
	self assert: true equals: (record at: 'kernel').
	self assert: ((record at: 'kernelText') includesSubstring: 'which a project never changes').
	self assert: false equals: (((self ask: session op: 'code.package' args: (self args: { 'name'. 'Web-Tools' })) at: 'result') at: 'kernel').
	listed := (self ask: (ToolSession on: connection) op: 'code.packages' args: Dictionary new) at: 'result'.
	self deny: (listed anySatisfy: [ :each | each includesKey: 'kernel' ])
]

{ #category : #'tests - project' }
ToolSessionTest >> testUnderAProjectTheApplicationsPackagesFollowItsDefinitions [
	"Slice WS-K42 (ADR-035 B.4, B.5): under a project a package defined at run time joins the application's names at its definition — the session and the test runs' default see it at once — and leaves them with its removal; redefined, its package.st is written; a package of the kernel is never redefined (refused, kernel) and never joins the names, and a name of the host's leaves them only once the registry no longer holds it."
	| files session writer package var reply forwarded |
	files := RecordingFiles new.
	session := self projectSessionOver: files.
	self assertRefusedKernel: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. 'Kernel-Objects'. 'redefine'. true. 'comment'. 'Redefined by ToolSessionTest.' })).
	self deny: (PackageManager packageNamed: #'Kernel-Objects') comment = 'Redefined by ToolSessionTest.'.
	self assertRefusedKernel: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. 'Examples-ProgrammingModel'. 'redefine'. true. 'requires'. #() })).
	self assert: #(#'Web-Tools') asArray equals: session applicationPackages.
	package := self scratchPackageIn: session.
	self assert: { #'Web-Tools'. package asSymbol } equals: session applicationPackages asArray.
	forwarded := (Json parse: (session forwardedTestRun: Dictionary new id: 7)) at: 'args'.
	self assert: { 'Web-Tools'. package } equals: (forwarded at: 'application') asArray.
	reply := (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'comment'. 'The application''s, redefined.' })) at: 'result'.
	self assert: { 'packageChanged'. { package, '/package.st' } } equals: { reply at: 'change'. reply at: 'written' }.
	self assert: ((files textAt: '/sources/', package, '/package.st') beginsWith: '"The application''s, redefined."').
	self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }).
	self assert: #(#'Web-Tools') asArray equals: session applicationPackages asArray.
	writer := SourcesWriterBeside on: '/sources' files: files applicationPackages: #(#'Web-Tools').
	writer noteApplicationPackage: 'Kernel-Numbers'.
	writer noteApplicationPackage: (self freshName: 'K42NotHeld').
	writer forgetApplicationPackage: 'Web-Tools'.
	writer syncPackage: 'Kernel-Numbers'.
	self assert: #(#'Web-Tools') asArray equals: writer applicationPackages asArray
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testWritesTheSourcesOfClassAndPackageChanges [
	"Under manytalk serve --sources-dir (ADR-021 D.6; slice WS-E8.2) the session asks its sources writer — here a SourcesWriter over RecordingFiles, a plain object — after every class and package change: code.definePackage writes the package.st, code.defineClass writes the new class's file whole, a header change rewrites its header in place and a new version the whole file, each reply naming the file under written; code.removeClass and code.removePackage write nothing and warn, naming the file and the directory to delete by hand."
	| files session package name path var reply text |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	self assert: (files textAt: '/sources/', package, '/package.st') notNil.
	self assert: ((files textAt: '/sources/', package, '/package.st') includesSubstring: '#requires : [ #''Kernel-Objects'' ]').
	name := (self freshName: 'E82Written') asString.
	path := '/sources/', package, '/', name, '.class.st'.
	reply := (self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #v ], #category : ''E82'''.
		'comment'. 'Written by ToolSessionTest.'.
		'methods'. { self args: { 'side'. 'instance'. 'source'. 'v ^ v'. 'category'. 'accessing' } } })) at: 'result'.
	self assert: { package, '/', name, '.class.st' } equals: (reply at: 'written').
	text := files textAt: path.
	self assert: (text beginsWith: '"Written by ToolSessionTest."').
	self assert: (text includesSubstring: '#fields : [ #v ]').
	self assert: (text includesSubstring: name, ' >> v [').
	reply := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #v ], #category : ''E82-Edited''' })) at: 'result'.
	self assert: { 'classChanged'. { package, '/', name, '.class.st' } } equals: { reply at: 'change'. reply at: 'written' }.
	self assert: ((files textAt: path) includesSubstring: '#category : ''E82-Edited''').
	reply := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #ValueObject, #kind : #value, #fields : [ #v, #w ], #category : ''E82-Edited'''. 'newVersion'. true })) at: 'result'.
	self assert: { 'classVersioned'. { package, '/', name, '.class.st' } } equals: { reply at: 'change'. reply at: 'written' }.
	self assert: ((files textAt: path) includesSubstring: '#fields : [ #v, #w ]').
	self assert: ((files textAt: path) includesSubstring: name, ' >> v [').
	reply := (self ask: session op: 'code.removeClass' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { #() asArray. 1 } equals: { reply at: 'written'. (reply at: 'warnings') size }.
	self assert: (((reply at: 'warnings') first) beginsWith: package, '/', name, '.class.st was not deleted').
	reply := (self ask: session op: 'code.removePackage' args: (self args: { 'name'. package })) at: 'result'.
	self assert: { #() asArray. 1 } equals: { reply at: 'written'. (reply at: 'warnings') size }.
	self assert: (((reply at: 'warnings') first) beginsWith: package, '/ was not deleted').
	self assert: (files textAt: path) notNil
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassWhoseClassSideOverridesNameIsEditedByItsDefinedName [
	"Slice WS-K43 (ADR-021 C.5, C.6; section 28.6.6; decision D6; TESSERA's finding 2): a class whose class side overrides name, answering another string, is defined, listed, described, exported, edited, written to its file and removed by the name it was defined under (Behavior nameOf:), never by what name answers. code.defineClass answers the defined name and warns that only the application's own code sees the override (since slice WS-K44's wording), the file is <package>/<defined name>.class.st with #name : #<defined name>, code.classes and code.class call the class not retired, code.export renders its defined name, a save reaches it and a save of the class-side name warns again, the override's removal and the class's removal reach it, retiredReferences 0; its metaclass is '<defined name> class' to the tools; and the class answers its own name to the application all along."
	| files session package name other path var reply var text var entry |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	name := (self freshName: 'K43Named') asString.
	other := name , 'Elsewhere'.
	path := '/sources/' , package , '/' , name , '.class.st'.
	[ reply := (self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #category : ''K43'''.
		'comment'. 'Named by ToolSessionTest.'.
		'methods'. {
			self args: { 'side'. 'class'. 'source'. 'name ^ ''' , other , ''''. 'category'. 'accessing' }.
			self args: { 'side'. 'instance'. 'source'. 'size ^ 1'. 'category'. 'accessing' } } })) at: 'result'.
	self assert: { name. 'classDefined'. { package , '/' , name , '.class.st' } } equals: { reply at: 'name'. reply at: 'change'. reply at: 'written' }.
	self assert: ((reply at: 'warnings') anySatisfy: [ :each | each includesSubstring: name , ' class >> name overrides name: only the application''s own code sees the override' ]).
	self deny: ((reply at: 'warnings') anySatisfy: [ :each | each includesSubstring: 'no class named' ]).
	self assert: other equals: (Smalltalk at: name asSymbol) name.
	self assert: name asSymbol equals: (Behavior nameOf: (Smalltalk at: name asSymbol)).
	self assert: name , ' class' equals: (Behavior nameOf: (Smalltalk at: name asSymbol) class).
	self assert: other , ' class' equals: (Smalltalk at: name asSymbol) class name.
	text := files textAt: path.
	self assert: (text includesSubstring: '#name : #' , name).
	self deny: (text includesSubstring: '#name : #' , other).
	self assert: (text includesSubstring: name , ' class >> name [').
	entry := ((self ask: session op: 'code.classes' args: (self args: { 'package'. package })) at: 'result') detect: [ :each | (each at: 'name') = name ].
	self assert: false equals: (entry at: 'retired').
	reply := (self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { name. false } equals: { reply at: 'name'. reply at: 'retired' }.
	self assert: ((reply at: 'definition') includesSubstring: '#name : #' , name).
	text := ((self ask: session op: 'code.export' args: (self args: { 'name'. name })) at: 'result') at: 'tonel'.
	self assert: (text includesSubstring: '#name : #' , name).
	self assert: (text includesSubstring: name , ' >> size [').
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'double ^ 2'. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	self deny: (((reply at: 'result') at: 'warnings') anySatisfy: [ :each | each includesSubstring: 'overrides' ]).
	self assert: ((files textAt: path) includesSubstring: name , ' >> double [').
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'class'. 'source'. 'name ^ ''' , other , 'Again'''. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	self assert: (((reply at: 'result') at: 'warnings') anySatisfy: [ :each | each includesSubstring: name , ' class >> name overrides name: only the application''s own code sees the override' ]).
	self assert: other , 'Again' equals: (Smalltalk at: name asSymbol) name.
	reply := self ask: session op: 'code.removeMethod' args: (self args: { 'class'. name. 'side'. 'class'. 'selector'. 'name' }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	self deny: ((files textAt: path) includesSubstring: name , ' class >> name [').
	self assert: name equals: (Smalltalk at: name asSymbol) name asString.
	reply := (self ask: session op: 'code.removeClass' args: (self args: { 'name'. name })) at: 'result'.
	self assert: 0 equals: (reply at: 'retiredReferences').
	self deny: (Smalltalk includesKey: name asSymbol) ]
		ensure: [
			(Smalltalk includesKey: name asSymbol) ifTrue: [ self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }) ].
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfItsOwnStateMisleadsNoTool [
	"The review of slice WS-K43 (its m1; ADR-021 C.5, C.6; ADR-035 B.5; decision D6): a class whose class side overrides one of the messages that tell what a class is — isClass, isMeta, class, instanceSide, package (without a project and under one), comment, category — is defined, described, edited on both sides, its override removed and the class removed as any other, the tools reading its own state without a message to it (Behavior isClass:, isMeta:, classOf:, instanceSideOf:, packageOf:, commentOf:, categoryOf:): the reply warns of the override; the file is <package>/<name>.class.st with the class's own comment and category; code.class answers them; a save lands in the class or its metaclass, never in the class an override names, and is written to the class's own file; the removals succeed. The review's probes, made tests."
	{ { 'isClass ^ false'. false }.
	  { 'isMeta ^ true'. false }.
	  { 'class ^ ToolSessionEditFixture class'. false }.
	  { 'instanceSide ^ ToolSessionEditFixture'. false }.
	  { 'package ^ #''Kernel-Tests'''. false }.
	  { 'package ^ #''Kernel-Objects'''. true }.
	  { 'comment ^ ''Fake comment.'''. false }.
	  { 'category ^ #Elsewhere'. false } } do: [ :case |
		self assertNoToolIsMisledBy: (case at: 1) underAProject: (case at: 2) ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> assertNoToolIsMisledBy: aSource underAProject: aBoolean [
	"testAClassSideOverrideOfItsOwnStateMisleadsNoTool's one case: a class whose class side defines aSource, through a session with a sources writer — under a project confined to Web-Tools when aBoolean, in a scratch package otherwise."
	| files var session var package name selector path var reply var class var text |
	files := RecordingFiles new.
	aBoolean
		ifTrue: [
			session := self projectSessionOver: files.
			package := 'Web-Tools' ]
		ifFalse: [
			session := ToolSession on: connection.
			session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
			package := self scratchPackageIn: session ].
	name := (self freshName: 'K43Own') asString.
	selector := (Parser parseMethod: aSource) selector.
	path := '/sources/' , package , '/' , name , '.class.st'.
	[ reply := self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #category : ''' , package , ''''.
		'comment'. 'Real comment.'.
		'methods'. { self args: { 'side'. 'class'. 'source'. aSource. 'category'. 'probing' } } }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: { package , '/' , name , '.class.st' } equals: ((reply at: 'result') at: 'written').
	self assert: (((reply at: 'result') at: 'warnings') anySatisfy: [ :each | each beginsWith: name , ' class >> ' , selector , ' overrides ' , selector ]) description: aSource.
	class := Smalltalk at: name asSymbol.
	text := files textAt: path.
	self assert: (text beginsWith: '"Real comment."') description: aSource.
	self assert: (text includesSubstring: '#category : ''' , package , '''') description: aSource.
	reply := (self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { name. package. package. 'Real comment.'. false } equals: { reply at: 'name'. reply at: 'package'. reply at: 'category'. reply at: 'comment'. reply at: 'retired' }.
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'k43Double ^ 2'. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: { package , '/' , name , '.class.st' } equals: ((reply at: 'result') at: 'written').
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'class'. 'source'. 'k43Triple ^ 3'. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: { package , '/' , name , '.class.st' } equals: ((reply at: 'result') at: 'written').
	self assert: (class includesSelector: #k43Double) description: aSource.
	self assert: ((Behavior classOf: class) includesSelector: #k43Triple) description: aSource.
	self deny: (ToolSessionEditFixture includesSelector: #k43Double).
	self deny: ((Behavior classOf: ToolSessionEditFixture) includesSelector: #k43Triple).
	self assert: ((files textAt: path) includesSubstring: name , ' >> k43Double [') description: aSource.
	reply := self ask: session op: 'code.removeMethod' args: (self args: { 'class'. name. 'side'. 'class'. 'selector'. selector asString }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self deny: ((Behavior classOf: class) includesSelector: selector).
	reply := self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self deny: (Smalltalk includesKey: name asSymbol) ]
		ensure: [
			(Smalltalk includesKey: name asSymbol) ifTrue: [
				class := Smalltalk at: name asSymbol.
				((Behavior classOf: class) includesSelector: selector) ifTrue: [ (Behavior classOf: class) removeSelector: selector ].
				self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }) ].
			self removeSelector: #k43Double from: ToolSessionEditFixture.
			self removeSelector: #k43Triple from: (Behavior classOf: ToolSessionEditFixture).
			aBoolean ifFalse: [ self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ] ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableMisleadsNoTool1 [
	"Slice WS-K44 (ADR-021 C.5, C.6; ADR-035's notes of the slice; decision D6): a class whose class side overrides one of the reflective protocol's messages or the object protocol's — a row of reflectiveOverrides, each a lie or a swallowed change — is described, browsed and edited as any other: the tools read the class and change its code without a message to it (Behavior's readers and writers, the behaviorReadOf and behaviorModifyOf primitives). Six representative rows (fullOverrides) go through the whole life of a class — defined, described, listed, browsed, inspected, saved on both sides, a method removed as a journal's replay removes it, defined again, a new version, removed, its file and the journal's prior states read from its own state —, two a test, here name and superclass, each without a project and under one (UnderAProject1 to 3); every other row the short check under a project (testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1 to 6). Every case runs in a scratch package of its own, defined and removed with it, so that no retired version piles up in a real package (WS-K44b, after 0.6.0's release gate: the 40 tests of two rows each took 71 s of the suite)."
	(self fullOverridesPart: 1) do: [ :source | self assertNoToolFollows: source underAProject: false ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableMisleadsNoToolUnderAProject1 [
	"testAClassSideOverrideOfTheTableMisleadsNoTool1 under a project (ADR-035 B.4, B.5), in a scratch application package of its own, where the kernel's refusals read the class's package and the methods' owners too."
	(self fullOverridesPart: 1) do: [ :source | self assertNoToolFollows: source underAProject: true ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableMisleadsNoTool2 [
	"testAClassSideOverrideOfTheTableMisleadsNoTool1's full rows isValueClass and addSelector:withMethod:, without a project."
	(self fullOverridesPart: 2) do: [ :source | self assertNoToolFollows: source underAProject: false ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableMisleadsNoToolUnderAProject2 [
	"testAClassSideOverrideOfTheTableMisleadsNoTool2 under a project (ADR-035 B.4, B.5), in a scratch application package of its own, where the kernel's refusals read the class's package and the methods' owners too."
	(self fullOverridesPart: 2) do: [ :source | self assertNoToolFollows: source underAProject: true ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableMisleadsNoTool3 [
	"testAClassSideOverrideOfTheTableMisleadsNoTool1's full rows = and isNil, without a project."
	(self fullOverridesPart: 3) do: [ :source | self assertNoToolFollows: source underAProject: false ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableMisleadsNoToolUnderAProject3 [
	"testAClassSideOverrideOfTheTableMisleadsNoTool3 under a project (ADR-035 B.4, B.5), in a scratch application package of its own, where the kernel's refusals read the class's package and the methods' owners too."
	(self fullOverridesPart: 3) do: [ :source | self assertNoToolFollows: source underAProject: true ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1 [
	"testAClassSideOverrideOfTheTableMisleadsNoTool1's short check (WS-K44b) of the rows of reflectiveOverrides that are not fullOverrides, briefOverridesPart: 1 here, in one scratch application package under a project — which runs every path a session without one runs, and the kernel's refusals besides —: each class defined with its override and a method, its file's header its own, described, taken through the steps where its row misled the tools before slice WS-K44 (briefStepsOf:), a method saved into it and its file, the class removed."
	self assertNoToolFollowsBriefly: (self briefOverridesPart: 1) underAProject: true
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject2 [
	"testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1's rows of briefOverridesPart: 2."
	self assertNoToolFollowsBriefly: (self briefOverridesPart: 2) underAProject: true
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject3 [
	"testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1's rows of briefOverridesPart: 3."
	self assertNoToolFollowsBriefly: (self briefOverridesPart: 3) underAProject: true
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject4 [
	"testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1's rows of briefOverridesPart: 4."
	self assertNoToolFollowsBriefly: (self briefOverridesPart: 4) underAProject: true
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject5 [
	"testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1's rows of briefOverridesPart: 5."
	self assertNoToolFollowsBriefly: (self briefOverridesPart: 5) underAProject: true
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject6 [
	"testAClassSideOverrideOfTheTableIsCheckedBrieflyUnderAProject1's rows of briefOverridesPart: 6."
	self assertNoToolFollowsBriefly: (self briefOverridesPart: 6) underAProject: true
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testTheMetaclassOfAClassWithOverridesIsReadAndChangedAsItsOwn [
	"Slice WS-K44 (ADR-021 C.6; decision D6), the metaclass's side: a message to a metaclass is Metaclass's, the kernel's, so a class side's overrides — here superclass, subclasses, methodDictionary, instanceVariableNames, isValueClass, addSelector:withMethod: and removeSelector: at once — mislead no message to the metaclass, and Behavior's readers answer for the metaclass exactly what its own messages answer: its superclass, chain, class-side instance variables, method dictionary and kind; for the class they answer its own state where its overrides lie. Saves and removals on the class side land in the metaclass through the writers, and the overrides themselves are listed, removed one by one and gone."
	| session package name var class var meta overrides var reply |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'K44Meta') asString.
	overrides := #('superclass ^ nil' 'subclasses ^ #()' 'methodDictionary ^ nil' 'instanceVariableNames ^ #()' 'isValueClass ^ true' 'addSelector: aSymbol withMethod: aMethod ^ self' 'removeSelector: aSymbol ^ self').
	[ reply := self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package.
		'definition'. (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''k44Slot'' ], #classInstVars : [ ''k44Meta'' ], #category : ''' , package , '''').
		'methods'. (overrides collect: [ :each | self args: { 'side'. 'class'. 'source'. each. 'category'. 'overriding' } ]) }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	class := Smalltalk at: name asSymbol.
	meta := Behavior classOf: class.
	"The class's own messages follow its overrides; the readers do not."
	self assert: { nil. #(). nil. #(). true } equals: { class superclass. class subclasses. class methodDictionary. class instanceVariableNames. class isValueClass }.
	self assert: { IdentityObject. #() asArray. #(#k44Slot) asArray. false } equals: { Behavior superclassOf: class. Behavior subclassesOf: class. ((Behavior instanceVariableNamesOf: class) collect: [ :each | each asSymbol ]) asArray. Behavior isValueClass: class }.
	"The metaclass's messages are Metaclass's: the readers answer what they answer."
	self assert: (Behavior isMeta: meta).
	self assert: IdentityObject class == (Behavior superclassOf: meta).
	self assert: meta superclass == (Behavior superclassOf: meta).
	self assert: meta withAllSuperclasses asArray equals: (Behavior withAllSuperclassesOf: meta) asArray.
	self assert: meta instanceVariableNames asArray equals: (Behavior instanceVariableNamesOf: meta) asArray.
	self assert: ((Behavior instanceVariableNamesOf: meta) anySatisfy: [ :each | each asString = 'k44Meta' ]).
	self assert: (meta methodDictionary keys asArray sorted: [ :a :b | a <= b ]) equals: ((Behavior methodDictionaryOf: meta) keys asArray sorted: [ :a :b | a <= b ]).
	self assert: ((overrides collect: [ :each | (Parser parseMethod: each) selector ]) allSatisfy: [ :each | Behavior includesSelector: each in: meta ]).
	self assert: { false. false } equals: { meta isValueClass. Behavior isValueClass: meta }.
	"A class-side save and its removal land in the metaclass."
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'class'. 'source'. 'k44Meta ^ k44Meta'. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	self assert: (Behavior includesSelector: #k44Meta in: meta).
	reply := (self ask: session op: 'code.protocols' args: (self args: { 'class'. name. 'side'. 'class' })) at: 'result'.
	self assert: #('accessing' 'overriding') asArray equals: (reply collect: [ :each | each at: 'name' ]) asArray.
	reply := self ask: session op: 'code.removeMethod' args: (self args: { 'class'. name. 'side'. 'class'. 'selector'. 'k44Meta' }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	self deny: (Behavior includesSelector: #k44Meta in: meta).
	"The overrides removed one by one, the swallowing ones among them; then the class."
	overrides do: [ :each | | selector |
		selector := (Parser parseMethod: each) selector.
		reply := self ask: session op: 'code.removeMethod' args: (self args: { 'class'. name. 'side'. 'class'. 'selector'. selector asString }).
		self assert: (reply includesKey: 'result') description: each , ': ' , (Json render: reply).
		self deny: (Behavior includesSelector: selector in: meta) description: each ].
	self assert: IdentityObject equals: class superclass.
	reply := self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	self assert: (reply includesKey: 'result') description: (Json render: reply) ]
		ensure: [
			(Smalltalk includesKey: name asSymbol) ifTrue: [ self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }) ].
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> fullOverrides [
	"The rows of reflectiveOverrides, and name, that go through a class's whole life (assertNoToolFollows:underAProject:; WS-K44b): the defined name, the superclass chain, the value kind, an install, the comparison and the nil test of a class — one of each kind of what misled the tools before slice WS-K44."
	^ #(
		'name ^ ''Elsewhere'''
		'superclass ^ ToolSessionEditFixture'
		'isValueClass ^ true'
		'addSelector: aSymbol withMethod: aMethod ^ self'
		'= anObject ^ true'
		'isNil ^ true' )
]

{ #category : #'support - class editing' }
ToolSessionTest >> fullOverridesPart: anInteger [
	"The full rows 2 * anInteger - 1 and 2 * anInteger, a test's share."
	^ self fullOverrides copyFrom: 2 * anInteger - 1 to: 2 * anInteger
]

{ #category : #'support - class editing' }
ToolSessionTest >> briefOverrides [
	"The rows of reflectiveOverrides the short check takes (assertNoToolFollowsBriefly:in:package:files:): all but fullOverrides."
	^ self reflectiveOverrides reject: [ :each | self fullOverrides includes: each ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> briefOverridesPart: anInteger [
	"The anInteger-th of six shares of briefOverrides, a test's: six rows, five in the last."
	| rows size |
	rows := self briefOverrides.
	size := rows size + 5 // 6.
	^ rows copyFrom: anInteger - 1 * size + 1 to: (anInteger * size min: rows size)
]

{ #category : #'support - class editing' }
ToolSessionTest >> reflectiveOverrides [
	"The class-side methods of the reflective protocol's table (slice WS-K44): every selector the tools sent a class before the slice beyond those slice WS-K43 covers — the chain, the subclasses, the method dictionary, the methods, the protocols, the variables and declarations, the shape and the value kind, the installs, the removals and a definition's steps —, each answering a lie or doing nothing: ToolSession class >> ownStateSelectors' second part; and since the slice's review (M1) = and hash, the object protocol a comparison of classes would send, which the tools compare by identity instead, and since its re-check (m2) isNil, notNil, ifNil:, ifNotNil:, isKindOf: and isMemberOf:, which the tools' nil and kind tests of a class no longer send."
	^ #(
		'superclass ^ ToolSessionEditFixture'
		'withAllSuperclasses ^ OrderedCollection new'
		'allInstanceVariableNames ^ #()'
		'subclasses ^ { ToolSessionEditFixture }'
		'allSubclasses ^ OrderedCollection new'
		'withAllSubclasses ^ OrderedCollection new'
		'methodDictionary ^ IdentityDictionary new'
		'selectors ^ #()'
		'includesSelector: aSymbol ^ false'
		'compiledMethodAt: aSymbol ^ nil'
		'compiledMethodAt: aSymbol ifAbsent: aBlock ^ aBlock value'
		'lookupSelector: aSymbol ^ nil'
		'protocols ^ #()'
		'protocolOf: aMethod ^ ''fake'''
		'selectorsInProtocol: aString ^ #()'
		'instanceVariableNames ^ #(''fake'')'
		'classVariableNames ^ #(''Fake'')'
		'classSideDeclarations ^ #()'
		'classVariableBindingAt: aSymbol ^ nil'
		'instanceShape ^ #bytes'
		'isValueClass ^ true'
		'valueDescriptor ^ nil'
		'addSelector: aSymbol withMethod: aMethod ^ self'
		'primAddSelector: aSymbol withMethod: aMethod ^ self'
		'privateAddSelector: aSymbol withMethod: aMethod ^ self'
		'removeSelector: aSymbol ^ self'
		'primRemoveSelector: aSymbol ^ self'
		'privateRemoveSelector: aSymbol ^ self'
		'privateSealDefined ^ self'
		'privateBind ^ self'
		'privateUpdate: anUpdate ^ self'
		'privateSealClassSide ^ self'
		'= anObject ^ true'
		'hash ^ 0'
		'isNil ^ true'
		'notNil ^ false'
		'ifNil: aBlock ^ aBlock value'
		'ifNotNil: aBlock ^ nil'
		'isKindOf: aClass ^ false'
		'isMemberOf: aClass ^ false' )
]


{ #category : #'support - class editing' }
ToolSessionTest >> assertNoToolFollowsBriefly: someSources underAProject: aBoolean [
	"The short check of someSources, rows of briefOverrides (WS-K44b): one session with a sources writer — under a project when aBoolean —, one scratch package defined for them and removed after them, each row's class defined, checked and removed in it (assertNoToolFollowsBriefly:in:package:files:), and since slice WS-K46 one class with every row at once given a new version (assertANewVersionFollowsNone:in:package:files:)."
	| files session package |
	files := RecordingFiles new.
	session := aBoolean
		ifTrue: [ self projectSessionOver: files ]
		ifFalse: [ (ToolSession on: connection) sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); yourself ].
	package := self scratchPackageIn: session.
	[ someSources do: [ :each | self assertNoToolFollowsBriefly: each in: session package: package files: files ].
	  self assertANewVersionFollowsNone: someSources in: session package: package files: files ]
		ensure: [ self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> assertANewVersionFollowsNone: someSources in: aSession package: aPackage files: someFiles [
	"The short check's journal and new version (slice WS-K46, the fx review's m2): one class whose class side defines every row of someSources at once — as testTheMetaclassOfAClassWithOverridesIsReadAndChangedAsItsOwn's seven do —, its instance method's source read back (code.source), the prior states the change journal writes of it and of that method (PackageManager stateTextOf:, read from the class's own state: nothing of an override's lie), and since the slice's review listed (code.classes), its class-side protocol browsed and its subclass link read, then given a new version with an instance variable more: classVersioned, version 2, the old version's methods, every override among them, recompiled into the new one, its file rewritten; and removed. One such class a test, not one a row, keeps the twelve tests near WS-K44b's time; a row that misled one of those paths fails its test."
	| name path header var reply var class var version var text var prior |
	name := (self freshName: 'K46Versioned') asString.
	path := '/sources/' , aPackage , '/' , name , '.class.st'.
	header := [ :vars | self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ' , vars , ' ], #classVars : [ ''var K44Shared'' ], #category : ''' , aPackage , '''' ].
	[ reply := self ask: aSession op: 'code.defineClass' args: (self args: {
		'package'. aPackage. 'definition'. (header value: '''k44Slot'''). 'comment'. 'Real comment.'.
		'methods'. (someSources collect: [ :each | self args: { 'side'. 'class'. 'source'. each. 'category'. 'probing' } ]) asArray , {
			self args: { 'side'. 'instance'. 'source'. 'k44Slot ^ k44Slot'. 'category'. 'accessing' } } }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	class := Smalltalk at: name asSymbol.
	"The source as code.source reads it, and the journal's record: the prior states PackageManager writes of the class and of a method, read from the class's own state."
	reply := (self ask: aSession op: 'code.source' args: (self args: { 'class'. name. 'side'. 'instance'. 'selector'. 'k44Slot' })) at: 'result'.
	self assert: { 'k44Slot ^ k44Slot'. 'accessing' } equals: { reply at: 'source'. reply at: 'category' } for: someSources printString.
	prior := PackageManager stateTextOf: 'class ' , name.
	self assert: ((prior includesSubstring: 'IdentityObject') and: [ (prior includesSubstring: 'k44Slot') and: [ prior includesSubstring: 'K44Shared' ] ]) description: prior.
	self deny: ((prior includesSubstring: 'ToolSessionEditFixture') or: [ (prior includesSubstring: 'fake') or: [ prior includesSubstring: 'Fake' ] ]) description: prior.
	prior := PackageManager stateTextOf: 'method ' , name , ' instance k44Slot'.
	self assert: (prior includesSubstring: 'k44Slot ^ k44Slot') description: prior.
	"The review of slice WS-K46 (its point 5): listed, its class-side protocol browsed, linked under its superclass."
	reply := (self ask: aSession op: 'code.classes' args: (self args: { 'package'. aPackage })) at: 'result'.
	self assert: (reply anySatisfy: [ :each | (each at: 'name') = name and: [ (each at: 'retired') not ] ]) description: someSources printString.
	reply := (self ask: aSession op: 'code.protocols' args: (self args: { 'class'. name. 'side'. 'class' })) at: 'result'.
	self assert: someSources size equals: ((self entryNamed: 'probing' in: reply) at: 'selectors') size for: someSources printString.
	self assert: ((Behavior subclassesOf: IdentityObject) anySatisfy: [ :each | each == class ]) description: someSources printString.
	reply := self ask: aSession op: 'code.defineClass' args: (self args: {
		'package'. aPackage. 'newVersion'. true. 'comment'. 'Real comment.'. 'definition'. (header value: '''k44Slot'', ''k44Other''') }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	self assert: { 'classVersioned'. 2 } equals: { (reply at: 'result') at: 'change'. (reply at: 'result') at: 'version' } for: someSources printString.
	version := Smalltalk at: name asSymbol.
	self deny: version == class.
	self assert: #('k44Slot' 'k44Other') asArray equals: ((Behavior instanceVariableNamesOf: version) collect: [ :each | each asString ]) asArray for: someSources printString.
	self assert: (Behavior includesSelector: #k44Slot in: version).
	someSources do: [ :each | | selector |
		selector := (Parser parseMethod: each) selector.
		self assert: (Behavior includesSelector: selector in: (Behavior classOf: version)) description: each ].
	text := someFiles textAt: path.
	self assert: ((text includesSubstring: '''k44Other''') and: [ (self text: text upTo: $}) includesSubstring: '#superclass : #IdentityObject' ]) description: text.
	reply := PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | refusal ].
	self deny: (reply isKindOf: CodeChangeRefusal) description: reply printString ]
		ensure: [ (Smalltalk includesKey: name asSymbol) ifTrue: [ PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> assertNoToolFollowsBriefly: aSource in: aSession package: aPackage files: someFiles [
	"One row of the short check (WS-K44b): a class whose class side defines aSource is defined with an instance method and written with its own header (superclass, instance and class variables, no #type or #kind), warned of as ownStateSelectors says, described, taken through the row's own steps (briefStepsOf:, where the row misled the tools before slice WS-K44), given a method saved into it and its file, and removed. Since slice WS-K46 (the fx review's m2) also the source written, both methods' chunks in the class's file; the other two paths the short check skipped, the journal's record and a new version, take the test's rows at once (assertANewVersionFollowsNone:in:package:files:)."
	| name selector path var reply var class var text header |
	name := (self freshName: 'K44Brief') asString.
	selector := (Parser parseMethod: aSource) selector.
	path := '/sources/' , aPackage , '/' , name , '.class.st'.
	header := self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''k44Slot'' ], #classVars : [ ''var K44Shared'' ], #category : ''' , aPackage , ''''.
	[ reply := self ask: aSession op: 'code.defineClass' args: (self args: {
		'package'. aPackage. 'definition'. header. 'comment'. 'Real comment.'.
		'methods'. {
			self args: { 'side'. 'class'. 'source'. aSource. 'category'. 'probing' }.
			self args: { 'side'. 'instance'. 'source'. 'k44Slot ^ k44Slot'. 'category'. 'accessing' } } }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: { 'classDefined'. 'identity'. { aPackage , '/' , name , '.class.st' } } equals: { (reply at: 'result') at: 'change'. (reply at: 'result') at: 'kind'. (reply at: 'result') at: 'written' } for: aSource.
	self assert: (((reply at: 'result') at: 'warnings') anySatisfy: [ :each | each beginsWith: name , ' class >> ' , selector , ' overrides ' , selector , ': only the application''s own code sees the override' ]) = (ToolSession ownStateSelectors includes: selector) description: aSource.
	class := Smalltalk at: name asSymbol.
	self assert: ((Behavior includesSelector: selector in: (Behavior classOf: class)) and: [ Behavior includesSelector: #k44Slot in: class ]) description: aSource.
	text := self text: (someFiles textAt: path) upTo: $}.
	self assert: ((text includesSubstring: '#superclass : #IdentityObject') and: [ (text includesSubstring: '''k44Slot''') and: [ text includesSubstring: '''var K44Shared''' ] ]) description: aSource , ': ' , text.
	self deny: ((text includesSubstring: 'fake') or: [ (text includesSubstring: 'Fake') or: [ (text includesSubstring: '#type') or: [ text includesSubstring: '#kind' ] ] ]) description: aSource , ': ' , text.
	"The source written (WS-K46): both methods' chunks in the file."
	text := someFiles textAt: path.
	self assert: ((text includesSubstring: name , ' class >> ' , (self text: selector asString upTo: $:)) and: [ text includesSubstring: name , ' >> k44Slot [' ]) description: aSource , ': ' , text.
	reply := (self ask: aSession op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { name. 'IdentityObject'. 'identity'. #('k44Slot') asArray. #('K44Shared') asArray } equals: { reply at: 'name'. reply at: 'superclass'. reply at: 'kind'. (reply at: 'instanceVariableNames') asArray. (reply at: 'classVariableNames') asArray } for: aSource.
	(self briefStepsOf: selector) do: [ :step | self briefStep: step of: aSource class: class name: name in: aSession package: aPackage header: header files: someFiles ].
	reply := self ask: aSession op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'k44Double ^ k44Slot ifNil: [ 2 ]'. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: ((Behavior includesSelector: #k44Double in: class) and: [ (someFiles textAt: path) includesSubstring: name , ' >> k44Double [' ]) description: aSource.
	"Removed through the manager, which refuses a class with subclasses — the tools' removal, its file's warning aside, is the full rows'."
	reply := PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | refusal ].
	self deny: (reply isKindOf: CodeChangeRefusal) description: aSource , ': ' , reply printString.
	self deny: (Smalltalk includesKey: name asSymbol) description: aSource ]
		ensure: [ (Smalltalk includesKey: name asSymbol) ifTrue: [ PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> briefStepsOf: aSelector [
	"The steps of the short check beyond its definition, description, save and removal that the row of aSelector needs, the step where it misled the tools before slice WS-K44 (WS-K44b): the protocols for the method dictionary's and the protocols' selectors, an inspection for the slots, a method's removal for the removals and includesSelector: (which a removal asks), a header defined again for the update and the shape; and since slice WS-K90 for ifNil: and ifNotNil: the sends that reach their lie and the literal sites that do not (assertTheNilRow:liesOnlyWhenSentTo:)."
	(#(#ifNil: #ifNotNil:) includes: aSelector) ifTrue: [ ^ #(#sent) ].
	(#(#methodDictionary #protocols #protocolOf: #selectorsInProtocol:) includes: aSelector) ifTrue: [ ^ #(#protocols) ].
	aSelector == #allInstanceVariableNames ifTrue: [ ^ #(#inspect) ].
	(#(#includesSelector: #removeSelector: #primRemoveSelector: #privateRemoveSelector:) includes: aSelector) ifTrue: [ ^ #(#removal) ].
	(#(#privateUpdate: #instanceShape) includes: aSelector) ifTrue: [ ^ #(#again) ].
	^ #()
]

{ #category : #'support - class editing' }
ToolSessionTest >> briefStep: aStep of: aSource class: aClass name: aName in: aSession package: aPackage header: aHeader files: someFiles [
	"One of briefStepsOf:'s steps for the class aClass named aName (WS-K44b)."
	| var reply |
	aStep == #protocols ifTrue: [
		reply := (self ask: aSession op: 'code.protocols' args: (self args: { 'class'. aName. 'side'. 'instance' })) at: 'result'.
		^ self assert: (reply anySatisfy: [ :each | (each at: 'name') = 'accessing' and: [ ((each at: 'selectors') collect: [ :one | one asString ]) asArray = #('k44Slot') asArray ] ]) description: aSource ].
	aStep == #inspect ifTrue: [
		reply := (self ask: aSession op: 'inspect.fields' ref: ((self evaluate: aName , ' new' in: aSession) at: 'object')) at: 'result'.
		^ self assert: #('k44Slot') asArray equals: (reply collect: [ :each | each at: 'name' ]) asArray for: aSource ].
	aStep == #removal ifTrue: [
		reply := self ask: aSession op: 'code.save' args: (self args: { 'class'. aName. 'side'. 'instance'. 'source'. 'k44Triple ^ 3'. 'category'. 'accessing' }).
		self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
		reply := self ask: aSession op: 'code.removeMethod' args: (self args: { 'class'. aName. 'side'. 'instance'. 'selector'. 'k44Triple' }).
		self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
		^ self deny: (Behavior includesSelector: #k44Triple in: aClass) description: aSource ].
	aStep == #sent ifTrue: [ ^ self assertTheNilRow: aSource liesOnlyWhenSentTo: aClass ].
	aStep == #again ifTrue: [
		reply := self ask: aSession op: 'code.defineClass' args: (self args: { 'package'. aPackage. 'definition'. aHeader. 'comment'. 'Another comment.' }).
		^ self assert: ((reply includesKey: 'result') and: [ ((reply at: 'result') at: 'change') = 'classChanged' and: [ (Behavior commentOf: aClass) = 'Another comment.' ] ]) description: aSource , ': ' , (Json render: reply) ].
	^ self error: 'no brief step ', aStep printString
]

{ #category : #'support - class editing' }
ToolSessionTest >> assertTheNilRow: aSource liesOnlyWhenSentTo: aClass [
	"The rows ifNil: and ifNotNil: since slice WS-K90 (ADR-004's amendment): with literal blocks either is an identity test with nil that sends nothing, so the class side's lie is reached only by a send — here with the block held in a variable, where it lies — and a literal site, a tool's or the application's, is not misled. The tools' own nil tests of a class stay == nil (ADR-035's WS-K44 notes); this step shows the row is no vacuous one: its override is in effect for every send."
	| selector block |
	selector := (Parser parseMethod: aSource) selector.
	block := [ #ran ].
	selector == #ifNil: ifTrue: [
		self assert: #ran equals: (aClass ifNil: block) for: aSource.
		^ self assert: (aClass ifNil: [ #ran ]) == aClass description: aSource ].
	self assert: nil equals: (aClass ifNotNil: block) for: aSource.
	self assert: #ran equals: (aClass ifNotNil: [ #ran ]) for: aSource
]

{ #category : #'support - class editing' }
ToolSessionTest >> text: aString upTo: aCharacter [
	"aString's characters before the first aCharacter, all of them when there is none."
	| at |
	at := aString indexOf: aCharacter.
	^ at = 0 ifTrue: [ aString ] ifFalse: [ aString copyFrom: 1 to: at - 1 ]
]

{ #category : #'support - class editing' }
ToolSessionTest >> assert: expected equals: actual for: aSource [
	"assert:equals: with the case's source and both values in the failure's text."
	self assert: expected = actual description: aSource , ': expected ' , expected printString , ', got ' , actual printString
]

{ #category : #'support - class editing' }
ToolSessionTest >> assertNoToolFollows: aSource underAProject: aBoolean [
	"testAClassSideOverrideOfTheTableMisleadsNoTool1's and its siblings' one case (slice WS-K44): a class whose class side defines aSource, through a session with a sources writer — under a project when aBoolean —, in a scratch package of its own, defined and removed with the case (WS-K44b: a real package kept every case's retired versions)."
	| files var session var package name selector path header var reply var class var version var text var prior |
	files := RecordingFiles new.
	aBoolean
		ifTrue: [ session := self projectSessionOver: files ]
		ifFalse: [
			session := ToolSession on: connection.
			session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files) ].
	package := self scratchPackageIn: session.
	name := (self freshName: 'K44Own') asString.
	selector := (Parser parseMethod: aSource) selector.
	path := '/sources/' , package , '/' , name , '.class.st'.
	header := self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''k44Slot'' ], #classVars : [ ''var K44Shared'' ], #category : ''' , package , ''''.
	[ "Defined with the override and a method on each side, bound, sealed and written."
	reply := self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'definition'. header. 'comment'. 'Real comment.'.
		'methods'. {
			self args: { 'side'. 'class'. 'source'. aSource. 'category'. 'probing' }.
			self args: { 'side'. 'instance'. 'source'. 'k44Slot ^ k44Slot'. 'category'. 'accessing' } } }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: { 'classDefined'. 'identity'. { package , '/' , name , '.class.st' } } equals: { (reply at: 'result') at: 'change'. (reply at: 'result') at: 'kind'. (reply at: 'result') at: 'written' } for: aSource.
	"The warning for a selector of ownStateSelectors; none for the object protocol's = and hash, which the tools never send a class to compare it (they compare by identity) and which are not warned of."
	self assert: (((reply at: 'result') at: 'warnings') anySatisfy: [ :each | each beginsWith: name , ' class >> ' , selector , ' overrides ' , selector , ': only the application''s own code sees the override' ]) = (ToolSession ownStateSelectors includes: selector) description: aSource.
	class := Smalltalk at: name asSymbol.
	self assert: (Behavior includesSelector: selector in: (Behavior classOf: class)) description: aSource.
	self assert: (Behavior includesSelector: #k44Slot in: class) description: aSource.
	self assert: ((Behavior subclassesOf: IdentityObject) anySatisfy: [ :each | each == class ]) description: aSource.
	text := files textAt: path.
	self assert: (text notNil and: [ text includesSubstring: '#superclass : #IdentityObject' ]) description: aSource.
	self assert: ((text includesSubstring: '''k44Slot''') and: [ text includesSubstring: '''var K44Shared''' ]) description: aSource.
	self deny: (((self text: text upTo: $}) includesSubstring: 'fake') or: [ (self text: text upTo: $}) includesSubstring: 'Fake' ]) description: aSource.
	self assert: (text includesSubstring: name , ' class >> ' , (self text: selector asString upTo: $:)) description: aSource.
	self assert: (text includesSubstring: name , ' >> k44Slot [') description: aSource.
	"Described, listed and browsed as it is."
	reply := (self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { name. 'IdentityObject'. 'identity'. #('k44Slot') asArray. #('K44Shared') asArray. false } equals: { reply at: 'name'. reply at: 'superclass'. reply at: 'kind'. (reply at: 'instanceVariableNames') asArray. (reply at: 'classVariableNames') asArray. reply at: 'retired' } for: aSource.
	self assert: ((reply at: 'definition') includesSubstring: '#superclass : #IdentityObject') description: aSource.
	reply := (self ask: session op: 'code.classes' args: (self args: { 'package'. package })) at: 'result'.
	self assert: (reply anySatisfy: [ :each | (each at: 'name') = name and: [ (each at: 'retired') not ] ]) description: aSource.
	reply := (self ask: session op: 'code.protocols' args: (self args: { 'class'. name. 'side'. 'instance' })) at: 'result'.
	self assert: (reply anySatisfy: [ :each | (each at: 'name') = 'accessing' and: [ ((each at: 'selectors') collect: [ :one | one asString ]) asArray = #('k44Slot') asArray ] ]) description: aSource.
	reply := (self ask: session op: 'code.protocols' args: (self args: { 'class'. name. 'side'. 'class' })) at: 'result'.
	self assert: (reply anySatisfy: [ :each | (each at: 'name') = 'probing' and: [ ((each at: 'selectors') collect: [ :one | one asString ]) asArray = { selector asString } ] ]) description: aSource.
	reply := (self ask: session op: 'inspect.fields' ref: ((self evaluate: name , ' new' in: session) at: 'object')) at: 'result'.
	self assert: #('k44Slot') asArray equals: (reply collect: [ :each | each at: 'name' ]) asArray for: aSource.
	reply := (self ask: session op: 'code.source' args: (self args: { 'class'. name. 'side'. 'instance'. 'selector'. 'k44Slot' })) at: 'result'.
	self assert: { 'k44Slot ^ k44Slot'. 'accessing' } equals: { reply at: 'source'. reply at: 'category' } for: aSource.
	"Saved on both sides, into the class and its metaclass and their file."
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'k44Double ^ k44Slot ifNil: [ 2 ]'. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'class'. 'source'. 'k44Triple ^ 3'. 'category'. 'accessing' }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: (Behavior includesSelector: #k44Double in: class) description: aSource.
	self assert: (Behavior includesSelector: #k44Triple in: (Behavior classOf: class)) description: aSource.
	text := files textAt: path.
	self assert: ((text includesSubstring: name , ' >> k44Double [') and: [ text includesSubstring: name , ' class >> k44Triple [' ]) description: aSource.
	"The journal's record — the prior states it writes, read from the class's own state — and a removal made again as a replay makes it, expecting the prior state."
	prior := PackageManager stateTextOf: 'class ' , name.
	self assert: ((prior includesSubstring: 'IdentityObject') and: [ (prior includesSubstring: 'k44Slot') and: [ prior includesSubstring: 'K44Shared' ] ]) description: aSource , ': ' , prior.
	self deny: ((prior includesSubstring: 'ToolSessionEditFixture') or: [ (prior includesSubstring: 'fake') or: [ prior includesSubstring: 'Fake' ] ]) description: aSource , ': ' , prior.
	prior := PackageManager stateTextOf: 'method ' , name , ' instance k44Double'.
	self assert: (prior includesSubstring: 'k44Double ^ k44Slot ifNil: [ 2 ]') description: aSource , ': ' , prior.
	reply := session expecting: prior during: [ self ask: session op: 'code.removeMethod' args: (self args: { 'class'. name. 'side'. 'instance'. 'selector'. 'k44Double' }) ].
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self deny: (Behavior includesSelector: #k44Double in: class) description: aSource.
	self deny: ((files textAt: path) includesSubstring: name , ' >> k44Double [') description: aSource.
	"Defined again: the header in place (its comment), then a new version with another instance variable, whose methods are the old version's recompiled."
	reply := self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. header. 'comment'. 'Another comment.' }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: 'classChanged' equals: ((reply at: 'result') at: 'change') for: aSource.
	self assert: 'Another comment.' equals: (Behavior commentOf: class) for: aSource.
	reply := self ask: session op: 'code.defineClass' args: (self args: {
		'package'. package. 'newVersion'. true. 'comment'. 'Another comment.'.
		'definition'. (self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''k44Slot'', ''k44Other'' ], #classVars : [ ''var K44Shared'' ], #category : ''' , package , '''') }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self assert: { 'classVersioned'. 2 } equals: { (reply at: 'result') at: 'change'. (reply at: 'result') at: 'version' } for: aSource.
	version := Smalltalk at: name asSymbol.
	self deny: version == class description: aSource.
	self assert: #('k44Slot' 'k44Other') asArray equals: ((Behavior instanceVariableNamesOf: version) collect: [ :each | each asString ]) asArray for: aSource.
	self assert: (Behavior includesSelector: selector in: (Behavior classOf: version)) description: aSource.
	self assert: ((Behavior includesSelector: #k44Slot in: version) and: [ Behavior includesSelector: #k44Triple in: (Behavior classOf: version) ]) description: aSource.
	self assert: ((files textAt: path) includesSubstring: '''k44Other''') description: aSource.
	"Removed."
	reply := self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	self assert: (reply includesKey: 'result') description: aSource , ': ' , (Json render: reply).
	self deny: (Smalltalk includesKey: name asSymbol) description: aSource ]
		ensure: [
			(Smalltalk includesKey: name asSymbol) ifTrue: [ self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }) ].
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'support - project' }
ToolSessionTest >> projectSessionOver: someFiles [
	"A session under a project (ADR-035 B.4, B.5; slice WS-AP1) whose sources writer — a SourcesWriter over someFiles, a plain object; the served one is an actor — is confined to the application package Web-Tools: every other package the image was built with is the kernel's here."
	| session |
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: someFiles applicationPackages: #(#'Web-Tools')).
	^ session
]

{ #category : #'support - project' }
ToolSessionTest >> assertRefusedKernel: aReply [
	"aReply is B.5's refusal: refused before effect with the reason kernel and a text; answers the error."
	| error |
	error := self errorOf: aReply.
	self assert: { 'refused'. 'kernel' } equals: { error at: 'tag'. error at: 'reason' }.
	self assert: ((error at: 'text') includesSubstring: 'kernel').
	^ error
]

{ #category : #'tests - project' }
ToolSessionTest >> testUnderAProjectAKernelMethodIsNeverSavedOverOrRemoved [
	"ADR-035 B.5 (the administrator's decision D119 question 4: overrides refused; slice WS-AP1): under a project — a session whose writer is confined to Web-Tools — saving a method of the kernel that exists is refused before effect, under its own category and under an extension category of the application's alike, and so are removing it and removing its protocol; a new method on a kernel class filed under a category of no application package is refused with the fix in the text. The method stays the very one, nothing is installed, and no file is written."
	| files session method source category var error |
	files := RecordingFiles new.
	session := self projectSessionOver: files.
	method := Number compiledMethodAt: #squared.
	source := method sourceCode.
	category := method category asString.
	error := self assertRefusedKernel: (self ask: session op: 'code.save' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'source'. source. 'category'. category })).
	self assert: ((error at: 'text') includesSubstring: 'Kernel-Numbers').
	self assert: ((error at: 'text') includesSubstring: '*Web-Tools').
	self assertRefusedKernel: (self ask: session op: 'code.save' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'source'. source. 'category'. '*Web-Tools' })).
	self assertRefusedKernel: (self ask: session op: 'code.removeMethod' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'selector'. 'squared' })).
	self assertRefusedKernel: (self ask: session op: 'code.removeProtocol' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'protocol'. category })).
	self assert: method == (Number compiledMethodAt: #squared).
	error := self assertRefusedKernel: (self ask: session op: 'code.save' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'source'. 'toolProjectProbe ^ 1'. 'category'. 'checks' })).
	self assert: ((error at: 'text') includesSubstring: 'Number.extension.st').
	self deny: (Number includesSelector: #toolProjectProbe).
	"An extension of a kernel class that a kernel superclass already understands is an override in effect (the integrator's ruling M2 on the review of WS-AP1): Integer inherits squared from Number."
	error := self assertRefusedKernel: (self ask: session op: 'code.save' args: (self args: { 'class'. 'Integer'. 'side'. 'instance'. 'source'. 'squared ^ 0'. 'category'. '*Web-Tools' })).
	self assert: ((error at: 'text') includesSubstring: 'would override Number >> squared').
	self deny: (Integer includesSelector: #squared).
	self assert: #() asArray equals: files writes
]

{ #category : #'tests - project' }
ToolSessionTest >> testUnderAProjectANewKernelExtensionIsTheApplicationsFile [
	"ADR-035 B.5 (slice WS-AP1): under a project a new method on a kernel class — a selector the class does not define — filed under an extension category of an application package is saved, and the confined writer writes it into that package's extension file alone, never the kernel class's own file; re-filing it under a category of the kernel is refused; removing it, and removing its protocol, are the application's changes and allowed."
	| files session var reply |
	files := RecordingFiles new.
	session := self projectSessionOver: files.
	[ reply := (self ask: session op: 'code.save' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'source'. 'toolProjectProbe ^ #probe'. 'category'. '*Web-Tools' })) at: 'result'.
	self assert: { 'Web-Tools/Number.extension.st' } equals: (reply at: 'written').
	self assert: #probe equals: 3 toolProjectProbe.
	self assert: ((files textAt: '/sources/Web-Tools/Number.extension.st') includesSubstring: 'Number >> toolProjectProbe [').
	self assert: (files textAt: '/sources/Kernel-Numbers/Number.class.st') isNil.
	self assertRefusedKernel: (self ask: session op: 'code.save' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'source'. 'toolProjectProbe ^ #moved'. 'category'. 'arithmetic' })).
	self assert: #probe equals: 3 toolProjectProbe.
	self ask: session op: 'code.save' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'source'. 'toolProjectOther ^ 2'. 'category'. '*Web-Tools' }).
	reply := (self ask: session op: 'code.removeMethod' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'selector'. 'toolProjectProbe' })) at: 'result'.
	self assert: { 'Web-Tools/Number.extension.st' } equals: (reply at: 'written').
	self deny: (Number includesSelector: #toolProjectProbe).
	reply := (self ask: session op: 'code.removeProtocol' args: (self args: { 'class'. 'Number'. 'side'. 'instance'. 'protocol'. '*Web-Tools' })) at: 'result'.
	self assert: #('toolProjectOther') asArray equals: (reply at: 'removed').
	self deny: ((files textAt: '/sources/Web-Tools/Number.extension.st') includesSubstring: 'toolProject').
	self assert: (files writes allSatisfy: [ :each | each beginsWith: '/sources/Web-Tools/' ]) ]
		ensure: [
			self removeSelector: #toolProjectProbe from: Number.
			self removeSelector: #toolProjectOther from: Number ]
]

{ #category : #'tests - project' }
ToolSessionTest >> testUnderAProjectTheKernelsClassesAndPackagesAreRefused [
	"ADR-035 B.5 (slice WS-AP1): under a project a class defined into a package of the kernel's root, a kernel class's header changed, a new version of one, a class moved into a kernel package, a kernel class removed and a kernel package removed are each refused before effect with the reason kernel — Examples-ProgrammingModel is such a package although PackageManager's own rule (ADR-021 C.6) would let its classes go —; a package defined at run time is the application's, and its package.st and a class's file are written."
	| files session package name keys definition header |
	files := RecordingFiles new.
	session := self projectSessionOver: files.
	name := (self freshName: 'AP1Kernel') asString.
	keys := ', #superclass : #IdentityObject, #category : #AP1'.
	self assertRefusedKernel: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. 'Kernel-Objects'. 'definition'. self header: name keys: keys })).
	self assert: (Smalltalk at: name asSymbol ifAbsent: [ nil ]) isNil.
	definition := ((self ask: session op: 'code.class' args: (self args: { 'name'. 'ExampleSavings' })) at: 'result') at: 'definition'.
	header := self header: 'ExampleSavings' keys: keys.
	self assertRefusedKernel: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. 'Examples-ProgrammingModel'. 'definition'. header })).
	self assertRefusedKernel: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. 'Examples-ProgrammingModel'. 'definition'. definition. 'newVersion'. true })).
	self assert: #'Examples-ProgrammingModel' equals: ExampleSavings category asSymbol.
	self assertRefusedKernel: (self ask: session op: 'code.removeClass' args: (self args: { 'name'. 'ExampleSavings' })).
	self assert: (Smalltalk at: #ExampleSavings) notNil.
	self assertRefusedKernel: (self ask: session op: 'code.removePackage' args: (self args: { 'name'. 'Examples-ProgrammingModel' })).
	package := self scratchPackageIn: session.
	self assert: (files textAt: '/sources/', package, '/package.st') notNil.
	"A class named like a global the kernel binds would rebind it (the integrator's ruling M1)."
	self assertRefusedKernel: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: 'Transcript' keys: keys })).
	self deny: (Smalltalk at: #Transcript) isClass.
	self assertRefusedKernel: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys, ', #package : #''Kernel-Objects''' })).
	self define: (self header: name keys: keys) in: package through: session.
	self assert: (files textAt: '/sources/', package, '/', name, '.class.st') notNil.
	self assertRefusedKernel: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. 'Kernel-Objects'. 'definition'. self header: name keys: keys, ', #package : #''Kernel-Objects''' })).
	self assert: package asSymbol equals: (Smalltalk at: name asSymbol) package.
	self assert: (files writes allSatisfy: [ :each | each beginsWith: '/sources/', package, '/' ])
]

{ #category : #'tests - project' }
ToolSessionTest >> testTheConfinedWriterWritesTheApplicationsPackagesAlone [
	"ADR-035 B.4, B.5 (slice WS-AP1): a sources writer confined to the application's packages answers their names to the session, writes the files of those packages and of packages defined at run time, and never a file of a package of the kernel's root — a kernel package's package.st is a warning, a kernel class's own file is left alone —; a writer without a project confines nothing, as before."
	| files writer var reply free |
	files := RecordingFiles new.
	writer := SourcesWriterBeside on: '/sources' files: files applicationPackages: #(#'Web-Tools').
	self assert: #(#'Web-Tools') asArray equals: writer applicationPackages.
	self assert: (writer mayWrite: 'Web-Tools').
	self deny: (writer mayWrite: 'Kernel-Numbers').
	self deny: (writer mayWrite: #'Examples-ProgrammingModel').
	self assert: (writer mayWrite: (self freshName: 'AP1RunTime')).
	reply := writer syncPackage: 'Kernel-Numbers'.
	self assert: #() asArray equals: (reply at: 1).
	self assert: (((reply at: 2) at: 1) includesSubstring: 'is a package of the kernel').
	reply := writer syncClass: 'Number' categories: #().
	self assert: { #() asArray. #() asArray } equals: { reply at: 1. reply at: 2 }.
	reply := writer syncClass: 'ToolSessionEditFixture' categories: #().
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (reply at: 1).
	self assert: #('/sources/Web-Tools/ToolSessionEditFixture.class.st') asArray equals: files writes.
	"A kernel class another kernel package extends (Behavior, under *System): neither its own file nor System's extension file is written (the review's m2)."
	reply := writer syncClass: 'Behavior' categories: #('*System').
	self assert: { #() asArray. #() asArray } equals: { reply at: 1. reply at: 2 }.
	self assert: #('/sources/Web-Tools/ToolSessionEditFixture.class.st') asArray equals: files writes.
	free := SourcesWriterBeside on: '/free' files: RecordingFiles new.
	self assert: free applicationPackages isNil.
	self assert: (free mayWrite: 'Kernel-Numbers').
	self assert: #('Kernel-Numbers/package.st') asArray equals: ((free syncPackage: 'Kernel-Numbers') at: 1)
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testAnswersTheCompilersWarningsForASave [
	"code.save's warnings (ADR-021 D.1; ADR-013's boundary-capture warnings; slice WS-E8.2): a saved method whose block sent to a boundary operation captures self of an identity class is warned about, worded as eval.evaluate words its warnings ('line L:C: ...'), and installed all the same; a method without such a block has none."
	| var session var warned var plain |
	[ session := ToolSession on: connection.
	warned := (self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. 'toolWarned ^ [ self yourself ] future'. 'category'. 'checks' })) at: 'result'.
	self assert: 1 equals: (warned at: 'warnings') size.
	self assert: (((warned at: 'warnings') first) beginsWith: 'line 1:').
	self assert: (((warned at: 'warnings') first) includesSubstring: 'captures self').
	self assert: (ToolSessionEditFixture includesSelector: #toolWarned).
	plain := (self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. 'toolWarned ^ #plain'. 'category'. 'checks' })) at: 'result'.
	self assert: #() asArray equals: (plain at: 'warnings') ]
		ensure: [ self removeSelector: #toolWarned from: ToolSessionEditFixture ]
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testShowsTheGeneratedMethodDerivedAndRefusesToChangeIt [
	"The class side's initializeDeclaredBindings that a class header's local, dynamic and once declarations generate (ADR-021 F.1) is derived (slice WS-E8.2): code.source answers generated true for it — false for a hand-written method —, and code.save and code.removeMethod of it are refused before effect (properties initializeDeclaredBindings), the generated method kept."
	| session source refusal removal |
	session := ToolSession on: connection.
	source := (self ask: session op: 'code.source' args: (self args: { 'class'. 'ClassSideFormsFixture'. 'side'. 'class'. 'selector'. 'initializeDeclaredBindings' })) at: 'result'.
	self assert: (source at: 'generated').
	self deny: (((self ask: session op: 'code.source' args: (self args: { 'class'. 'ClassSideFormsFixture'. 'side'. 'class'. 'selector'. 'defaultRule' })) at: 'result') at: 'generated').
	refusal := self errorOf: (self ask: session op: 'code.save' args: (self args: { 'class'. 'ClassSideFormsFixture'. 'side'. 'class'. 'source'. 'initializeDeclaredBindings
	^ self'. 'category'. 'class initialization' })).
	self assert: { 'refused'. #('initializeDeclaredBindings') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	removal := self errorOf: (self ask: session op: 'code.removeMethod' args: (self args: { 'class'. 'ClassSideFormsFixture'. 'side'. 'class'. 'selector'. 'initializeDeclaredBindings' })).
	self assert: { 'refused'. #('initializeDeclaredBindings') asArray } equals: { removal at: 'tag'. removal at: 'properties' }.
	self assert: (session isGeneratedMethod: ClassSideFormsFixture class >> #initializeDeclaredBindings)
]

{ #category : #'tests - class editing' }
ToolSessionTest >> testPushesClassAndPackageChangesAsEvents [
	"The class and package kinds of code.changed (ADR-021 C.7; slice WS-E8.2): a session subscribed receives another session's package definition, class definition, new version, class removal and package removal as { kind, class, side, selector, epoch } — packageDefined, classDefined, classVersioned, classRemoved, packageRemoved, the class or package name under class, side and selector null —, in that order, the epochs never decreasing (a package change advances no code-modification epoch; the class changes do)."
	| watcher editor package name events |
	watcher := ToolSession on: connection.
	connection queue: '{"id": 1, "op": "code.subscribe", "args": {}}'.
	watcher step.
	editor := ToolSession on: RecordingConnection new.
	package := (self freshName: 'E82Evented') asString.
	name := (self freshName: 'E82EventedClass') asString.
	{
		Dictionary new at: 'op' put: 'code.definePackage'; at: 'args' put: (self args: { 'name'. package. 'requires'. #('Kernel-Objects') }); yourself.
		Dictionary new at: 'op' put: 'code.defineClass'; at: 'args' put: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject' }); yourself.
		Dictionary new at: 'op' put: 'code.defineClass'; at: 'args' put: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ]'. 'newVersion'. true }); yourself.
		Dictionary new at: 'op' put: 'code.removeClass'; at: 'args' put: (self args: { 'name'. name }); yourself.
		Dictionary new at: 'op' put: 'code.removePackage'; at: 'args' put: (self args: { 'name'. package }); yourself }
		doWithIndex: [ :request :index |
			editor connection queue: (Json render: (request at: 'id' put: index; yourself)).
			editor step ].
	self assert: (editor connection sentObjects allSatisfy: [ :each | each includesKey: 'result' ]) description: (Json render: editor connection sentObjects).
	SystemChangeNotifier flush.
	self assert: watcher pump.
	events := ((connection sentObjects select: [ :each | each includesKey: 'event' ]) collect: [ :each | each at: 'data' ])
		select: [ :each | (each at: 'class') = package or: [ (each at: 'class') = name ] ].
	self assert: #('packageDefined' 'classDefined' 'classVersioned' 'classRemoved' 'packageRemoved') asArray equals: (events collect: [ :each | each at: 'kind' ]) asArray.
	self assert: (events allSatisfy: [ :each | (each at: 'side') isNil and: [ (each at: 'selector') isNil ] ]).
	2 to: events size do: [ :index | self assert: ((events at: index - 1) at: 'epoch') <= ((events at: index) at: 'epoch') ].
	self assert: ((events at: 2) at: 'epoch') < ((events at: 4) at: 'epoch')
]

{ #category : #'support - durable sessions' }
ToolSessionTest >> durableSessionOn: aConnection [
	"A durable session over aConnection as manytalk serve makes one (ToolSession >> serveAs:token:queue:control:; slice WS-E9.0) but driven by this test: its own evaluator actor, a fresh request queue through which the test hands it connections and cancels as the listener would (hand:to:as:; the test answers connectionFor: for the handles it hands), the control cell's three cells and a grace period of 200 ms; a cancelled turn has two minutes to end before the session answers itself (cancelGraceMillis:; slice WS-LIM), so that a busy machine changes no test's reply — a test of that answer sets its own. The caller finishes it (finish closes the evaluator actor)."
	| session |
	handles isNil ifTrue: [ handles := Dictionary new ].
	session := ToolSession on: aConnection.
	session graceMillis: 200; connections: self; cancelGraceMillis: 120000.
	session
		serveAs: 900000 + (self identityHash \\ 99991)
		token: (SessionToken withText: 'toolSessionTestId')
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 3 initial: nil).
	^ session
]

{ #category : #'support - durable sessions' }
ToolSessionTest >> connectionFor: aHandle [
	"What a durable session builds for a handle this test handed it (ToolSession >> connections:): the test's RecordingConnection."
	^ handles at: aHandle
]

{ #category : #'support - durable sessions' }
ToolSessionTest >> hand: aConnection to: aSession as: aHandle [
	"Play the listener: hand aSession the connection of aHandle — a SessionRequest #attach on its queue —, as HttpServer >> attach:handle:queue:token: does for a newer connection presenting its id."
	handles at: aHandle put: aConnection.
	(SharedQueue on: aSession requestQueue reference) nextPut: (SessionRequest attach: aHandle)
]

{ #category : #'support - durable sessions' }
ToolSessionTest >> serve: aSession until: aBlock [
	"Serve aSession slice by slice until aBlock answers true; other processes — its evaluator's turns — make progress meanwhile."
	1 to: 400000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		aSession serveSlice ifFalse: [
			aBlock value ifTrue: [ ^ self ].
			^ self fail: 'the session retired before the awaited condition held' ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #'support - durable sessions' }
ToolSessionTest >> reply: anId on: aConnection [
	"The reply aConnection received for the request anId, or nil."
	^ aConnection sentObjects
		detect: [ :each | (each includesKey: 'id') and: [ (each at: 'id') = anId ] ]
		ifNone: [ nil ]
]

{ #category : #'support - durable sessions' }
ToolSessionTest >> events: aName on: aConnection [
	"The data of the pushes named aName that aConnection received, in order."
	^ ((aConnection sentObjects select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = aName ])
		collect: [ :each | each at: 'data' ]) asArray
]

{ #category : #'support - durable sessions' }
ToolSessionTest >> holding: heldName until: releasedName [
	"A ScheduleScript that holds every process arriving at the checkpoint heldName until some process has arrived at releasedName: an evaluation held in its evaluator's turn until the test releases it — or never."
	| script |
	script := ScheduleScript named: heldName.
	script checkpoint: heldName.
	script checkpoint: releasedName.
	script order: releasedName before: heldName.
	^ script
]

{ #category : #'tests - durable sessions' }
ToolSessionTest >> testADurableSessionAnswersWhileItsEvaluationRuns [
	"Two processes per session (the owner's decision D42, slice WS-E9.0): the front process answers every operation that does not read the session's objects while its evaluator actor's turn runs an evaluation — held at a checkpoint —, and the evaluation's reply follows once it ends. The connection's first frame is session.attached (a new session: resumed false, the session's id, number and evaluator, no evaluation running); while the evaluation runs, its pid is in the control cell's third cell and server.evaluations lists that turn as this session's own; once it ends, the cell is cleared."
	| session first data var evaluations var own var pid |
	connection keepOpen.
	session := self durableSessionOn: connection.
	[ self runSchedule: (self holding: #toolDurableAnswersHeld until: #toolDurableAnswersReleased) during: [
		session announce: false.
		connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "Checkpoint reach: #toolDurableAnswersHeld. 3 + 4"}}'.
		connection queue: '{"id": 2, "op": "session.ping", "args": {}}'.
		connection queue: '{"id": 3, "op": "code.class", "args": {"name": "Fraction"}}'.
		self serve: session until: [ (self reply: 3 on: connection) notNil and: [ session evaluationPid notNil ] ].
		self assert: (self reply: 1 on: connection) isNil.
		self assert: session isEvaluating.
		self assert: 'pong' equals: ((self reply: 2 on: connection) at: 'result').
		self assert: 'Fraction' equals: (((self reply: 3 on: connection) at: 'result') at: 'name').
		pid := session evaluationPid.
		connection queue: '{"id": 4, "op": "server.evaluations", "args": {}}'.
		self serve: session until: [ (self reply: 4 on: connection) notNil ].
		evaluations := ((self reply: 4 on: connection) at: 'result') at: 'evaluations'.
		own := evaluations detect: [ :each | each at: 'own' ] ifNone: [ nil ].
		Checkpoint reach: #toolDurableAnswersReleased.
		self serve: session until: [ (self reply: 1 on: connection) notNil ] ] ]
		ensure: [ session finish ].
	self assert: '7' equals: (((self reply: 1 on: connection) at: 'result') at: 'printString').
	self assert: session evaluationPid isNil.
	first := connection sentObjects first.
	self assert: 'session.attached' equals: (first at: 'event').
	data := first at: 'data'.
	self assert: { false. session number. session evaluatorName. false. 'toolSessionTestId' }
		equals: { data at: 'resumed'. data at: 'number'. data at: 'evaluator'. data at: 'evaluating'. data at: 'session' }.
	self assert: own notNil.
	self assert: { pid. session number. session evaluatorName }
		equals: { own at: 'pid'. own at: 'session'. own at: 'evaluator' }
]

{ #category : #'tests - durable sessions' }
ToolSessionTest >> testATabsPackageRedefinitionIsRecordedAsItsOtherChanges [
	"The review of slice WS-K42, n3 (D144: every tab of the page is one writer, the browser): a tab's code.definePackage with redefine — a durable session as manytalk serve makes one, the page's path — is recorded under the tab's writer, browser session N, as the same tab's code.save is, and no other writer than another tab's."
	| session queue package records |
	session := self durableSessionOn: connection.
	queue := SharedQueue new: 256.
	package := (self freshName: 'K42Tab') asString.
	SystemChangeNotifier flush.
	SystemChangeNotifier subscribe: queue reference.
	[ session announce: false.
	connection queue: (Json render: (Dictionary new at: 'id' put: 1; at: 'op' put: 'code.definePackage'; at: 'args' put: (self args: { 'name'. package. 'requires'. #('Kernel-Objects') }); yourself)).
	connection queue: (Json render: (Dictionary new at: 'id' put: 2; at: 'op' put: 'code.definePackage'; at: 'args' put: (self args: { 'name'. package. 'redefine'. true. 'comment'. 'Redefined by a tab.' }); yourself)).
	connection queue: (self saveRequest: 3 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolTabWriter ^ 1' category: nil epoch: nil).
	self serve: session until: [ (self reply: 3 on: connection) notNil ].
	SystemChangeNotifier flush ]
		ensure: [
			SystemChangeNotifier unsubscribe: queue reference.
			session finish ].
	records := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [ records add: queue next ].
	[ | redefined saved |
	self assert: 'packageChanged' equals: (((self reply: 2 on: connection) at: 'result') at: 'change').
	redefined := records detect: [ :each | each kind == #packageChanged and: [ each className == package asSymbol ] ] ifNone: [ nil ].
	saved := records detect: [ :each | each kind == #methodAdded and: [ each selector == #toolTabWriter ] ] ifNone: [ nil ].
	self assert: redefined notNil.
	self assert: saved notNil.
	self assert: 'browser session ', session number printString equals: redefined writer.
	self assert: saved writer equals: redefined writer.
	self deny: (SystemChangeNotifier isAnotherWriter: redefined writer than: 'browser session 5') ]
		ensure: [
			(ToolSessionEditFixture includesSelector: #toolTabWriter) ifTrue: [ ToolSessionEditFixture removeSelector: #toolTabWriter ].
			PackageManager apply: (PackageRemoval name: package asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #'tests - durable sessions' }
ToolSessionTest >> testAReloadReattachesWhileAnEvaluationRuns [
	"A reload (D42): the connection ends while an evaluation runs — held at a checkpoint —, and the session detaches and lives on; a newer connection presenting its id, handed over as the listener does, reattaches: its first frame is session.attached, resumed, the evaluation still running; once the evaluation ends its outcome reaches the new connection as eval.completed with the purpose the page gave it, and the object an earlier evaluation answered is still inspectable under its handle. The ended connection receives nothing more."
	| session second var handle var attached var completed var inspected |
	connection keepOpen.
	session := self durableSessionOn: connection.
	second := RecordingConnection new keepOpen; yourself.
	[ self runSchedule: (self holding: #toolDurableReloadHeld until: #toolDurableReloadReleased) during: [
		session announce: false.
		connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "OrderedCollection new add: 3; add: 4; yourself"}}'.
		self serve: session until: [ (self reply: 1 on: connection) notNil ].
		handle := ((self reply: 1 on: connection) at: 'result') at: 'object'.
		connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "Checkpoint reach: #toolDurableReloadHeld. 6 * 7", "purpose": "print"}}'.
		self serve: session until: [ session evaluationPid notNil ].
		connection endInput.
		self serve: session until: [ session isAttached not ].
		self deny: session isRetired.
		self hand: second to: session as: 2.
		self serve: session until: [ session isAttached ].
		attached := (self events: 'session.attached' on: second) first.
		Checkpoint reach: #toolDurableReloadReleased.
		self serve: session until: [ (self events: 'eval.completed' on: second) notEmpty ].
		completed := (self events: 'eval.completed' on: second) first.
		second queue: '{"id": 1, "op": "inspect.object", "args": {"ref": ', handle printString, '}}'.
		self serve: session until: [ (self reply: 1 on: second) notNil ].
		inspected := (self reply: 1 on: second) at: 'result' ] ]
		ensure: [ session finish ].
	self assert: (attached at: 'resumed').
	self assert: (attached at: 'evaluating').
	self assert: session number equals: (attached at: 'number').
	self assert: '42' equals: ((completed at: 'result') at: 'printString').
	self assert: 'print' equals: (completed at: 'purpose').
	self assert: 'OrderedCollection' equals: (inspected at: 'className').
	self assert: (self reply: 2 on: connection) isNil.
	self assert: (self events: 'eval.completed' on: connection) isEmpty
]

{ #category : #'tests - durable sessions' }
ToolSessionTest >> testADetachedSessionLivesForItsGracePeriodAndWhileItEvaluates [
	"The grace period (D42): a detached session waits for a reattach for as long as an evaluation of it runs — here longer than its grace period —, then for the grace period again once the evaluation has ended, and then retires: serveSlice answers false, a connection handed over afterwards is refused — closed, so that its page starts a new session —, and finish closes the evaluator actor."
	| session late var start |
	connection keepOpen.
	session := self durableSessionOn: connection.
	late := RecordingConnection new keepOpen; yourself.
	[ self runSchedule: (self holding: #toolDurableGraceHeld until: #toolDurableGraceReleased) during: [
		session announce: false.
		connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "Checkpoint reach: #toolDurableGraceHeld. 1"}}'.
		self serve: session until: [ session evaluationPid notNil ].
		connection endInput.
		self serve: session until: [ session isAttached not ].
		start := SystemClock monotonicMillis.
		self serve: session until: [ SystemClock monotonicMillis - start > (session graceMillis * 5 // 2) ].
		self deny: session isRetired.
		Checkpoint reach: #toolDurableGraceReleased.
		self serve: session until: [ session isEvaluating not ].
		self deny: session isRetired ].
		start := SystemClock monotonicMillis.
		[ session serveSlice and: [ SystemClock monotonicMillis - start < 10000 ] ] whileTrue: [ Processor yield ].
		self assert: session isRetired.
		self assert: SystemClock monotonicMillis - start >= (session graceMillis // 2).
		self hand: late to: session as: 3.
		session finish.
		self deny: late isOpen ]
		ensure: [ session finish ].
	self waitUntil: [ session evaluatorReference isTerminated ]
]

{ #category : #'tests - durable sessions' }
ToolSessionTest >> testANewerConnectionTakesTheSessionOver [
	"A takeover (D42): a newer connection presenting the id of a session that is attached — Chrome's Duplicate tab copies the id with the tab's session storage — takes the session: the older connection gets the final push session.takenOver with the session's number and is closed, and the newer one gets session.attached, resumed, and is served."
	| session second taken |
	connection keepOpen.
	session := self durableSessionOn: connection.
	second := RecordingConnection new keepOpen; yourself.
	[ session announce: false.
	connection queue: '{"id": 1, "op": "session.ping", "args": {}}'.
	self serve: session until: [ (self reply: 1 on: connection) notNil ].
	self hand: second to: session as: 2.
	self serve: session until: [ (self events: 'session.attached' on: second) notEmpty ].
	second queue: '{"id": 1, "op": "session.ping", "args": {}}'.
	self serve: session until: [ (self reply: 1 on: second) notNil ] ]
		ensure: [ session finish ].
	taken := self events: 'session.takenOver' on: connection.
	self assert: 1 equals: taken size.
	self assert: session number equals: (taken first at: 'number').
	self assert: 'session.takenOver' equals: (connection sentObjects last at: 'event').
	self deny: connection isOpen.
	self assert: ((self events: 'session.attached' on: second) first at: 'resumed').
	self assert: 'pong' equals: ((self reply: 1 on: second) at: 'result')
]

{ #category : #'tests - durable sessions' }
ToolSessionTest >> testACancelOfTheEvaluationLeavesTheSessionAndItsObjects [
	"server.cancelEvaluation of this session's own evaluation (D42): the front process cancels the request it made — the evaluator's turn, held at a checkpoint the test releases only afterwards, unwinds at its park —, answers true, and the evaluation's reply is the error evaluationCancelled; the session, its connection, the object an earlier evaluation answered and the evaluator go on — the object is still inspectable, a later evaluation answers — and the pid is cleared. A second cancel of that pid finds no evaluation of this session: without a listener it is unavailable; without a pid it is a badRequest."
	| session var handle var pid |
	connection keepOpen.
	session := self durableSessionOn: connection.
	[ self runSchedule: (self holding: #toolDurableCancelHeld until: #toolDurableCancelNever) during: [
		session announce: false.
		connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "OrderedCollection new add: 5; yourself"}}'.
		self serve: session until: [ (self reply: 1 on: connection) notNil ].
		handle := ((self reply: 1 on: connection) at: 'result') at: 'object'.
		connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "Checkpoint reach: #toolDurableCancelHeld. 1"}}'.
		self serve: session until: [ session evaluationPid notNil and: [ self isProcessNamed: session evaluatorName waitingOn: #checkpoint ] ].
		pid := session evaluationPid.
		connection queue: '{"id": 3, "op": "server.cancelEvaluation", "args": {"pid": ', pid printString, '}}'.
		self serve: session until: [ (self reply: 2 on: connection) notNil and: [ (self reply: 3 on: connection) notNil ] ].
		connection queue: '{"id": 4, "op": "inspect.object", "args": {"ref": ', handle printString, '}}'.
		connection queue: '{"id": 5, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
		connection queue: '{"id": 6, "op": "server.cancelEvaluation", "args": {"pid": ', pid printString, '}}'.
		connection queue: '{"id": 7, "op": "server.cancelEvaluation", "args": {}}'.
		self serve: session until: [ (self reply: 5 on: connection) notNil and: [ (self reply: 7 on: connection) notNil ] ].
		Checkpoint reach: #toolDurableCancelNever ] ]
		ensure: [ session finish ].
	self assert: true equals: ((self reply: 3 on: connection) at: 'result').
	self assert: 'evaluationCancelled' equals: (((self reply: 2 on: connection) at: 'error') at: 'tag').
	self assert: 'OrderedCollection' equals: (((self reply: 4 on: connection) at: 'result') at: 'className').
	self assert: '7' equals: (((self reply: 5 on: connection) at: 'result') at: 'printString').
	self assert: 'unavailable' equals: (((self reply: 6 on: connection) at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((self reply: 7 on: connection) at: 'error') at: 'tag').
	self assert: session evaluationPid isNil
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testACancelledCleanupThatNeverEndsIsGivenUpAfterTheGrace [
	"Slice WS-LIM (ADR-035 E.4; section 8.3): a tab's evaluation cancelled in a cleanup that never ends, waiting and computing alike. After the grace the session answers it, evaluationCancelled with stillRunning naming the turn's process; the request queued behind it and one sent later are refused evaluatorBusy, naming it too; what the front process answers goes on, and the process is among the diagnostics' and is the session's evaluation still. A second cancel of it answers true. Once the cleanup ends the session evaluates again, by itself, and nothing more is sent for the evaluation given up."
	LastingCleanupFixture kinds do: [ :kind | self checkACleanupGivenUp: kind ]
]

{ #category : #'support - cleanups' }
ToolSessionTest >> checkACleanupGivenUp: aKind [
	| session var pid var refused var again reply still |
	connection := RecordingConnection new keepOpen; yourself.
	session := self durableSessionOn: connection.
	session cancelGraceMillis: 30.
	LastingCleanupFixture hold: aKind.
	[ session announce: false.
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUpAfter42"}}'.
	self serve: session until: [ LastingCleanupFixture hasBegun ].
	pid := session evaluationPid.
	connection queue: '{"id": 2, "op": "inspect.object", "args": {"ref": 1}}'.
	connection queue: '{"id": 3, "op": "server.cancelEvaluation", "args": {"pid": ', pid printString, '}}'.
	self serve: session until: [ (self reply: 2 on: connection) notNil ].
	self deny: session isEvaluating.
	self assert: pid equals: session evaluationPid.
	self assert: (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 1) = pid ]).
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	connection queue: '{"id": 5, "op": "session.ping", "args": {}}'.
	connection queue: '{"id": 6, "op": "server.cancelEvaluation", "args": {"pid": ', pid printString, '}}'.
	self serve: session until: [ (self reply: 6 on: connection) notNil ].
	LastingCleanupFixture release.
	again := self evaluateOnceFree: session from: 10 ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	reply := (self reply: 1 on: connection) at: 'error'.
	self assert: 'evaluationCancelled' equals: (reply at: 'tag').
	still := reply at: 'stillRunning'.
	self assert: 1 equals: still size.
	self assert: pid equals: (still first at: 'pid').
	self assert: session evaluatorName equals: (still first at: 'process').
	self assert: ((reply at: 'text') includesSubstring: 'process ', pid printString).
	#(2 4) do: [ :id |
		refused := (self reply: id on: connection) at: 'error'.
		self assert: 'evaluatorBusy' equals: (refused at: 'tag').
		self assert: pid equals: ((refused at: 'stillRunning') first at: 'pid') ].
	self assert: 'pong' equals: ((self reply: 5 on: connection) at: 'result').
	self assert: true equals: ((self reply: 6 on: connection) at: 'result').
	self assert: '7' equals: again.
	self assert: 1 equals: (self repliesTo: 1 on: connection)
]

{ #category : #'support - cleanups' }
ToolSessionTest >> sleepServing: aSession until: aBlock [
	"Serve aSession, ten milliseconds' sleep after each slice — in which the reference executor's virtual clock moves, on which a test run's limits stand —, until aBlock is true."
	[ aBlock value ] whileFalse: [
		aSession serveSlice.
		SystemClock sleepMillis: 10 ]
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testATabsTestRunGoesOnBesideTestsWhoseCleanupsNeverEnd [
	"Slice WS-LIM (ADR-035 E.3): test.run asked by a browser tab's session, no workspace: two tests cancelled at their limits in cleanups that never end. The runner leaves both, runs the tests beside them and the run is answered, stillRunning naming each test and its process; the session evaluates at once. Run again with a longer limit as long as a busy machine let a limit pass before a held test was in its cleanup."
	| session var limit var id var result var free still |
	connection keepOpen.
	session := self durableSessionOn: connection.
	session cancelGraceMillis: 50.
	limit := 500.
	id := 1.
	[ session announce: false.
	[ LastingCleanupFixture hold: #waiting.
	connection queue: '{"id": ', id printString, ', "op": "test.run", "args": {"class": "LastingCleanupFixture", "timeoutMillis": ', limit printString, '}}'.
	self sleepServing: session until: [ (self reply: id on: connection) notNil ].
	result := (self reply: id on: connection) at: 'result'.
	limit < 100000 and: [ (result at: 'stillRunning' ifAbsent: [ #() ]) size < 2 ] ] whileTrue: [
		LastingCleanupFixture release.
		limit := limit * 10.
		id := id + 1 ].
	free := self evaluateOnceFree: session from: 100.
	self assert: LastingCleanupFixture isRunning ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	self assert: #(2 0 2 0) asArray equals: { result at: 'passed'. result at: 'failed'. result at: 'errors'. result at: 'skipped' }.
	still := result at: 'stillRunning'.
	self assert: #('Web-Tools.LastingCleanupFixture>>testFailsAndCleansUpWhenHeld' 'Web-Tools.LastingCleanupFixture>>testParksAndCleansUpWhenHeld') asArray equals: (still collect: [ :each | each at: 'test' ]) asArray.
	still do: [ :each |
		self assert: LastingCleanupFixture processName equals: (each at: 'process').
		self assert: (each at: 'pid') isInteger ].
	self assert: '7' equals: free.
	[ LastingCleanupFixture isRunning ] whileTrue: [ SystemClock sleepMillis: 1 ]
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testATabsCancelledTestRunIsAnsweredBesideACleanupThatNeverEnds [
	"Slice WS-LIM (ADR-035 E.3): a tab's test run cancelled from a Processes view while its test parks, whose cleanup then never ends: the runner leaves the test after two fifths of the session's grace, the run is answered evaluationCancelled, once, and the session evaluates again while the test's process goes on."
	| session var free |
	connection keepOpen.
	session := self durableSessionOn: connection.
	session cancelGraceMillis: 5000.
	LastingCleanupFixture hold: #waiting.
	[ session announce: false.
	connection queue: '{"id": 1, "op": "test.run", "args": {"class": "LastingCleanupFixture", "selector": "testParksAndCleansUpWhenHeld", "timeoutMillis": ', LastingCleanupFixture parkMillis printString, '}}'.
	self serve: session until: [ LastingCleanupFixture bodyRuns ].
	connection queue: '{"id": 2, "op": "server.cancelEvaluation", "args": {"pid": ', session evaluationPid printString, '}}'.
	self sleepServing: session until: [ (self reply: 1 on: connection) notNil ].
	free := self evaluateOnceFree: session from: 100.
	self assert: LastingCleanupFixture isRunning ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	self assert: 'evaluationCancelled' equals: (((self reply: 1 on: connection) at: 'error') at: 'tag').
	self assert: 1 equals: (self repliesTo: 1 on: connection).
	self assert: '7' equals: free.
	[ LastingCleanupFixture isRunning ] whileTrue: [ SystemClock sleepMillis: 1 ]
]

{ #category : #'support - cleanups' }
ToolSessionTest >> evaluateOnceFree: aSession from: anId [
	"The printString of 3 + 4 once aSession evaluates again after a turn it gave up: asked again, under the next id, as long as it is refused evaluatorBusy — the turn ends some steps after its cleanup, or once a test runner in it left its test. That runner's grace is a sleep, and the reference executor's clock moves only while every process sleeps, so I sleep, serving aSession, until it is rid of the turn: to ask without end would read every reply before again for each question, and take the test's step budget."
	| var id |
	id := anId.
	[ connection queue: '{"id": ', id printString, ', "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	self serve: aSession until: [ (self reply: id on: connection) notNil ].
	(self reply: id on: connection) includesKey: 'result' ] whileFalse: [
		self assert: 'evaluatorBusy' equals: (((self reply: id on: connection) at: 'error') at: 'tag').
		SystemClock sleepMillis: 1.
		self sleepServing: aSession until: [ aSession isLingering not ].
		id := id + 1 ].
	^ ((self reply: id on: connection) at: 'result') at: 'printString'
]

{ #category : #'support - cleanups' }
ToolSessionTest >> repliesTo: anId on: aConnection [
	"How many replies to the request anId aConnection received."
	^ (aConnection sentObjects select: [ :each | (each at: 'id' ifAbsent: [ nil ]) = anId ]) size
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testAWorkspacesCancelEndsEveryRequestOfItsCall [
	"Slice WS-LIM (ADR-035 E.4): the cancel of an MCP workspace's call names the last request the endpoint sent. The running one is cancelled, one behind it never runs, one the session has not read yet is refused when it comes, each answered evaluationCancelled; a request sent after the cancel runs. A cancel with the pid of another process does nothing."
	| session var pid var later |
	connection keepOpen.
	session := self durableSessionOn: connection.
	session beWorkspace: 'wlastingcleanup' named: 'several'.
	LastingCleanupFixture hold: #waiting.
	[ session announce: false.
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUp"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUp"}}'.
	self serve: session until: [ LastingCleanupFixture hasBegun and: [ session pendingAnswers = 2 ] ].
	pid := session evaluationPid.
	self deny: (session take: (SessionRequest cancelEvaluation: pid + 1 through: 3)).
	self assert: (session take: (SessionRequest cancelEvaluation: pid through: 3)).
	connection queue: '{"id": 3, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUp"}}'.
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	self serve: session until: [ (self reply: 4 on: connection) notNil ].
	later := LastingCleanupFixture begun ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	#(1 2 3) do: [ :id |
		self assert: 'evaluationCancelled' equals: (((self reply: id on: connection) at: 'error') at: 'tag').
		self assert: 1 equals: (self repliesTo: id on: connection) ].
	self assert: 1 equals: later.
	self assert: '7' equals: (((self reply: 4 on: connection) at: 'result') at: 'printString')
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testACancelReachesTheRunningRequestLast [
	"ADR-035 E.4: the evaluator takes the next request as soon as the running one has ended, so the session cancels those behind it first. Here the cancel of the running one returns only when the evaluator is past it (CancelledRequestFixture): it has begun a further request of the call, or has answered the one of the next call. Of the cancelled call the first alone has begun."
	| session var requests var begun |
	connection keepOpen.
	session := self durableSessionOn: connection.
	session beWorkspace: 'wlastingcleanup' named: 'ordered'.
	LastingCleanupFixture hold: #waiting.
	[ session announce: false.
	#(1 2 3) do: [ :id | connection queue: '{"id": ', id printString, ', "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUp"}}' ].
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	self serve: session until: [ LastingCleanupFixture hasBegun and: [ session pendingAnswers = 4 ] ].
	requests := session instVarNamed: 'answers'.
	requests at: 1 put: (CancelledRequestFixture
		for: requests first
		until: [ LastingCleanupFixture begun > 1 or: [ requests last isAnswered ] ]).
	self assert: (session take: (SessionRequest cancelEvaluation: nil through: 3)).
	self serve: session until: [ (self reply: 4 on: connection) notNil ].
	begun := LastingCleanupFixture begun ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	self assert: 1 equals: begun.
	#(1 2 3) do: [ :id |
		self assert: 'evaluationCancelled' equals: (((self reply: id on: connection) at: 'error') at: 'tag').
		self assert: 1 equals: (self repliesTo: id on: connection) ].
	self assert: '7' equals: (((self reply: 4 on: connection) at: 'result') at: 'printString')
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testACancelAtTheEndOfARunLeavesOneEntry [
	"Slice WS-LIM (ADR-035 J.9): a cancel that comes as a test run or an evaluation ends leaves exactly one entry in the change journal, wherever it comes (CancelledTurnFixture). One that waited for the run's last cleanup is accepted at the explicit point behind it, before the outcome is noted: #cancelled. One that comes when the entry is about to be written waits until it is, since that is a cleanup's work: #succeeded, what ran, though the turn is cancelled then."
	| journal |
	journal := SharedQueue new: 64 producers: #many consumers: #one.
	ChangeJournal install: journal reference.
	[ #('"op": "test.run", "args": {"class": "LastingCleanupFixture"}' '"op": "eval.evaluate", "args": {"source": "3 + 4"}') do: [ :request |
		#(#afterTheRun #cancelled #beforeTheEntry #succeeded) pairsDo: [ :moment :outcome | | log task outcomes |
			log := SharedStorage size: 1 initial: nil.
			task := Task execute: [
				Processor activeProcess name: 'ToolSessionTest cancelled'.
				(CancelledTurnFixture cancelledBy: log at: moment) answer: '{"id": 1, ', request, '}' ].
			log at: 1 put: task cancellation.
			self assert: task observation awaitOutcome isCancelled.
			outcomes := OrderedCollection new.
			[ journal isEmpty ] whileFalse: [ outcomes add: journal next outcome ].
			self assert: (Array with: outcome) equals: outcomes asArray ] ] ]
		ensure: [ ChangeJournal install: recorder ]
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testALateCancelLeavesTheNextCallAlone [
	"Slice WS-LIM: the cancel of an MCP workspace's call may reach the session after the call's answer, when the endpoint has sent the next one already: it is for the requests up to its id, 3 here, and the running request 4 goes on and answers its value. Request 5, cancelled up to 5, ends evaluationCancelled."
	| session |
	connection keepOpen.
	session := self durableSessionOn: connection.
	session beWorkspace: 'wlastingcleanup' named: 'late'.
	[ session announce: false.
	#(4 5) do: [ :id |
		LastingCleanupFixture hold: #waiting.
		connection queue: '{"id": ', id printString, ', "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUp. 3 + 4"}}'.
		self serve: session until: [ LastingCleanupFixture hasBegun ].
		session take: (SessionRequest cancelEvaluation: nil through: (id = 4 ifTrue: [ 3 ] ifFalse: [ 5 ])).
		id = 4 ifTrue: [ LastingCleanupFixture release ].
		self serve: session until: [ (self reply: id on: connection) notNil ] ] ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	self assert: '7' equals: (((self reply: 4 on: connection) at: 'result' ifAbsent: [ Dictionary new ]) at: 'printString' ifAbsent: [ nil ]).
	self assert: 'evaluationCancelled' equals: (((self reply: 5 on: connection) at: 'error') at: 'tag')
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testATurnCancelledAsItRecordsItsPidLeavesNoPid [
	"Slice WS-LIM: a cancel may find a turn that has just written its pid into the control cell and done nothing else: the cell is cleared all the same, or the workspace would be busy for good and no later turn recorded. A turn within a turn leaves the pid of the one around it, before and after its own end."
	| cells var task seen |
	cells := SharedStorage size: 4 initial: nil.
	task := Task execute: [
		Processor activeProcess name: 'ToolSessionTest recording'.
		(ToolEvaluator newActorBehaviour: (ControlCellFixture on: cells)) recordingTurn: [ cells at: 4 put: #ran ] ].
	[ (cells at: 3) notNil ] whileFalse: [ SystemClock sleepMillis: 1 ].
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: (cells at: 3) isNil.
	self assert: (cells at: 4) isNil.
	task := Task execute: [ | evaluator |
		Processor activeProcess name: 'ToolSessionTest recording'.
		evaluator := ToolEvaluator newActorBehaviour: cells.
		evaluator recordingTurn: [ | pid |
			pid := cells at: 3.
			evaluator recordingTurn: [ cells at: 1 put: (cells at: 3) = pid ].
			cells at: 2 put: (cells at: 3) = pid.
			pid ] ].
	seen := task observation awaitOutcome result.
	self assert: seen isInteger.
	self assert: (cells at: 1).
	self assert: (cells at: 2).
	self assert: (cells at: 3) isNil
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testTheListenerIsToldOfTheEndOfEveryEvaluationARefusalEnds [
	"Slice WS-LIM (ADR-035 K.3): an evaluation and a test run queued behind a turn the session gives up are refused before they run; the listener, told of their start when they were queued, is told of their end, #evaluationCancelled, at once, and of the given-up one's once it ended. An inspection has neither."
	| session log listener told |
	connection keepOpen.
	log := SharedStorage size: 5 initial: 0.
	log at: 5 put: #().
	listener := self fixtureOn: log named: 'listenerStandInForActivities'.
	told := [ (listener request: #yourself) value.
	log at: 5 ].
	session := self durableSessionOn: connection.
	session listener: listener.
	session cancelGraceMillis: 5.
	LastingCleanupFixture hold: #waiting.
	[ session announce: false.
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUpAfter42"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "2"}}'.
	connection queue: '{"id": 3, "op": "test.run", "args": {"class": "LastingCleanupFixture"}}'.
	connection queue: '{"id": 4, "op": "inspect.object", "args": {"ref": 1}}'.
	self serve: session until: [ LastingCleanupFixture hasBegun and: [ session pendingAnswers = 4 ] ].
	self assert: #(#evaluationStarted #evaluationStarted #evaluationStarted) asArray equals: told value.
	self assert: (session cancelEvaluationIn: session evaluationPid).
	self serve: session until: [ (self reply: 4 on: connection) notNil ].
	self assert: #(#evaluationStarted #evaluationStarted #evaluationStarted #evaluationCancelled #evaluationCancelled) asArray equals: told value.
	LastingCleanupFixture release.
	self serve: session until: [ session isLingering not ].
	self assert: 6 equals: told value size.
	self assert: #evaluationCancelled equals: told value last ]
		ensure: [
			LastingCleanupFixture release.
			session finish ]
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testACleanupThatEndsWithinTheGraceIsAnsweredAsItEnded [
	"Slice WS-LIM: a cancelled evaluation whose cleanup ends within the grace — the time was up before the session looked, too: the end is looked at first — is answered by its own end, evaluationCancelled without stillRunning, and the next evaluation runs at once."
	| session reply |
	connection keepOpen.
	session := self durableSessionOn: connection.
	LastingCleanupFixture hold: #waiting.
	[ session announce: false.
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUpAfter42"}}'.
	self serve: session until: [ LastingCleanupFixture hasBegun ].
	self assert: (session cancelEvaluationIn: session evaluationPid).
	LastingCleanupFixture release.
	"The session is not served meanwhile: it finds the turn ended and the grace passed at once. The evaluator answers this request after the turn's end."
	(session evaluatorReference request: #yourself) awaitOutcome.
	session cancelGraceMillis: 0.
	self serve: session until: [ (self reply: 1 on: connection) notNil ].
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	self serve: session until: [ (self reply: 2 on: connection) notNil ] ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	reply := (self reply: 1 on: connection) at: 'error'.
	self assert: 'evaluationCancelled' equals: (reply at: 'tag').
	self deny: (reply includesKey: 'stillRunning').
	self assert: '7' equals: (((self reply: 2 on: connection) at: 'result') at: 'printString')
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testTheSessionsAnswerAndTheTurnsEndAtOneMoment [
	"Slice WS-LIM: a turn that ends at about the moment the session gives it up, the cleanup released by another process when the grace of 1 to 4 ms has passed, or 1 ms earlier, and 0 to 255 yields later, so that some rounds end one way and some the other. Whichever comes first, in every round: exactly one reply for the evaluation, evaluationCancelled; the evaluator free afterwards; and one entry of the change journal for it, #cancelled, which the turn itself writes. The two orders by themselves are the two tests before."
	| journal session var entries |
	connection keepOpen.
	journal := SharedQueue new: 512 producers: #many consumers: #one.
	session := self durableSessionOn: connection.
	session beWorkspace: 'wlastingcleanup' named: 'race'.
	ChangeJournal install: journal reference.
	[ session announce: false.
	1 to: 24 do: [ :round | | id releaser |
		id := round * 100.
		LastingCleanupFixture hold: #waiting.
		session cancelGraceMillis: round \\ 4 + 1.
		connection queue: '{"id": ', id printString, ', "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUpAfter42. ', id printString, '"}}'.
		self serve: session until: [ LastingCleanupFixture hasBegun ].
		self assert: (session cancelEvaluationIn: session evaluationPid).
		releaser := self releaserAt: SystemClock monotonicMillis + session cancelGraceMillis - (round \\ 2) after: (1 bitShift: round // 3) - 1.
		"Answered, by the turn's end or without it."
		self serve: session until: [ session isEvaluating not ].
		releaser awaitOutcome.
		self assert: '7' equals: (self evaluateOnceFree: session from: id + 1).
		self assert: 'evaluationCancelled' equals: (((self reply: id on: connection) at: 'error') at: 'tag').
		self assert: 1 equals: (self repliesTo: id on: connection) ] ]
		ensure: [
			LastingCleanupFixture release.
			ChangeJournal install: recorder.
			session finish ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	entries := entries select: [ :each | each kind == #evaluation and: [ each outcome == #cancelled ] ].
	self assert: 24 equals: entries size
]

{ #category : #'support - cleanups' }
ToolSessionTest >> releaserAt: aMillis after: aCount [
	"A Task that waits, yielding, until the monotonic clock is at aMillis, yields aCount times more and then releases the fixture's cleanup."
	^ Task execute: [
		[ SystemClock monotonicMillis >= aMillis ] whileFalse: [ Processor yield ].
		aCount timesRepeat: [ Processor yield ].
		LastingCleanupFixture release.
		true ]
]

{ #category : #'tests - cleanups' }
ToolSessionTest >> testADetachedSessionRetiresBesideACleanupItGaveUp [
	"Slice WS-LIM: a session whose connection ended is not kept by an evaluation it gave up, as it is by one that runs: its grace period passes and it retires while the cleanup goes on, whose process is still among the diagnostics' and ends by itself once the cleanup does."
	| session var pid var retired |
	connection keepOpen.
	session := self durableSessionOn: connection.
	session cancelGraceMillis: 5; graceMillis: 5.
	LastingCleanupFixture hold: #waiting.
	[ session announce: false.
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "LastingCleanupFixture cleanUpAfter42"}}'.
	self serve: session until: [ LastingCleanupFixture hasBegun ].
	pid := session evaluationPid.
	connection queue: '{"id": 2, "op": "server.cancelEvaluation", "args": {"pid": ', pid printString, '}}'.
	self serve: session until: [ (self reply: 1 on: connection) notNil ].
	connection close.
	retired := false.
	1 to: 400000 do: [ :i | retired ifFalse: [ retired := session serveSlice not. Processor yield ] ].
	self assert: retired.
	session finish.
	self assert: (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 1) = pid ]) ]
		ensure: [
			LastingCleanupFixture release.
			session finish ].
	[ RuntimeDiagnostics processes noneSatisfy: [ :row | (row at: 1) = pid ] ] whileFalse: [ SystemClock sleepMillis: 1 ]
]

{ #category : #'tests - durable sessions' }
ToolSessionTest >> testCancelsAnotherSessionsEvaluationThroughTheListener [
	"server.cancelEvaluation of another session's evaluation (D42): a pid that is not this session's own evaluation's is asked of the listener actor — here the fixture standing in for it, which answers #cancelled, or #notFound for 0 —, so that no session holds another's capability; and the session the listener hands a #cancelEvaluation — here the test plays the listener — cancels its own evaluation when the pid is its evaluation's, ignoring any other, and the evaluation answers evaluationCancelled while the session goes on."
	| log listener asker replies session var pid var requests |
	log := SharedStorage size: 4 initial: 0.
	listener := self fixtureOn: log named: 'listenerStandInForEvaluations'.
	asker := ToolSession on: connection.
	asker listener: listener.
	connection queue: '{"id": 1, "op": "server.cancelEvaluation", "args": {"pid": 4343}}'.
	connection queue: '{"id": 2, "op": "server.cancelEvaluation", "args": {"pid": 0}}'.
	asker run.
	replies := connection sentObjects.
	self assert: 2 equals: replies size.
	self assert: true equals: ((replies at: 1) at: 'result').
	self assert: 'notFound' equals: (((replies at: 2) at: 'error') at: 'tag').
	(listener request: #yourself) value.
	self assert: 0 equals: (log at: 4).
	connection := RecordingConnection new keepOpen; yourself.
	session := self durableSessionOn: connection.
	[ self runSchedule: (self holding: #toolDurableOtherHeld until: #toolDurableOtherNever) during: [
		session announce: false.
		connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "Checkpoint reach: #toolDurableOtherHeld. 1"}}'.
		self serve: session until: [ session evaluationPid notNil and: [ self isProcessNamed: session evaluatorName waitingOn: #checkpoint ] ].
		pid := session evaluationPid.
		requests := SharedQueue on: session requestQueue reference.
		requests nextPut: (SessionRequest cancelEvaluation: pid + 1000000).
		self serve: session until: [ requests isEmpty ].
		self assert: (self reply: 1 on: connection) isNil.
		requests nextPut: (SessionRequest cancelEvaluation: pid).
		self serve: session until: [ (self reply: 1 on: connection) notNil ].
		connection queue: '{"id": 2, "op": "session.ping", "args": {}}'.
		self serve: session until: [ (self reply: 2 on: connection) notNil ].
		Checkpoint reach: #toolDurableOtherNever ] ]
		ensure: [ session finish ].
	self assert: 'evaluationCancelled' equals: (((self reply: 1 on: connection) at: 'error') at: 'tag').
	self assert: 'pong' equals: ((self reply: 2 on: connection) at: 'result')
]

{ #category : #'support - references' }
ToolSessionTest >> referencesRequest: anOperation selector: aSelectorOrNil with: anArray [
	"The JSON text of a code.implementors or code.senders request for aSelectorOrNil (no selector when nil), with the further arguments { key. value ... } of anArray."
	| args |
	args := self args: anArray.
	aSelectorOrNil isNil ifFalse: [ args at: 'selector' put: aSelectorOrNil ].
	^ Json render: (Dictionary new at: 'id' put: 1; at: 'op' put: anOperation; at: 'args' put: args; yourself)
]

{ #category : #'support - references' }
ToolSessionTest >> references: anOperation of: aSelector [
	"The result of code.implementors or code.senders for aSelector with every method on one page (the largest limit)."
	^ (self replyTo: (self referencesRequest: anOperation selector: aSelector with: { 'limit'. ToolSession methodListLimitMaximum })) at: 'result'
]

{ #category : #'support - references' }
ToolSessionTest >> addressesIn: aResult [
	"The methods of a code.implementors or code.senders result as 'Class side selector' Strings, in their order."
	^ ((aResult at: 'methods') collect: [ :row | (row at: 'class') , ' ' , (row at: 'side') , ' ' , (row at: 'selector') ]) asArray
]

{ #category : #'support - references' }
ToolSessionTest >> literalFramesOf: aCompiledCode include: aSymbol [
	"Whether the literal frame of aCompiledCode or of one of its blocks, nested ones included, holds aSymbol."
	aCompiledCode literals do: [ :each |
		each == aSymbol ifTrue: [ ^ true ].
		(each class == CompiledBlock and: [ self literalFramesOf: each include: aSymbol ]) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #'tests - references' }
ToolSessionTest >> testAnswersTheImplementorsOfASelectorPaged [
	"code.implementors (ADR-022 J row 7; slice WS-E9.1): the classes bound to their names that define printOn: themselves — PackageManager implementorsOf:, the manager's selector index —, sorted by class and side, each the browser's address of the method { class, side, selector, package, protocol } read through reflection; total counts them all, methods holds at most limit of them (methodListLimit by default) from the 1-based position from on, nothing past the last; a class-side implementor; a selector nothing defines: total 0, no method, kind ordinary, no note; badRequest for a missing or empty selector and a from or a limit out of range."
	| result rows names all manager page tail none |
	result := (self replyTo: (self referencesRequest: 'code.implementors' selector: 'printOn:' with: #())) at: 'result'.
	self assert: #('from' 'kind' 'limit' 'methods' 'note' 'selector' 'total') asArray equals: (self keysOf: result).
	self assert: 'printOn:' equals: (result at: 'selector').
	self assert: 'ordinary' equals: (result at: 'kind').
	self assert: (result at: 'note') isNil.
	self assert: (PackageManager implementorsOf: #printOn:) size equals: (result at: 'total').
	self assert: (result at: 'total') > ToolSession methodListLimit.
	self assert: 1 equals: (result at: 'from').
	self assert: ToolSession methodListLimit equals: (result at: 'limit').
	rows := result at: 'methods'.
	self assert: ToolSession methodListLimit equals: rows size.
	self assert: (rows allSatisfy: [ :row | (self keysOf: row) = #('class' 'package' 'protocol' 'selector' 'side') asArray and: [ (row at: 'selector') = 'printOn:' ] ]).
	names := (rows collect: [ :row | row at: 'class' ]) asArray.
	2 to: names size do: [ :index | self assert: (names at: index - 1) <= (names at: index) ].
	all := (self references: 'code.implementors' of: 'printOn:') at: 'methods'.
	self assert: (result at: 'total') equals: all size.
	manager := all detect: [ :row | (row at: 'class') = 'PackageManager' ] ifNone: [ nil ].
	self assert: manager notNil.
	self assert: 'instance' equals: (manager at: 'side').
	self assert: 'System' equals: (manager at: 'package').
	self assert: 'printing' equals: (manager at: 'protocol').
	page := (self replyTo: (self referencesRequest: 'code.implementors' selector: 'printOn:' with: { 'from'. ToolSession methodListLimit + 1. 'limit'. 20 })) at: 'result'.
	self assert: ToolSession methodListLimit + 1 equals: (page at: 'from').
	self assert: 20 equals: (page at: 'limit').
	self assert: ((page at: 'total') - ToolSession methodListLimit min: 20) equals: (page at: 'methods') size.
	self assert: (all at: ToolSession methodListLimit + 1) equals: ((page at: 'methods') at: 1).
	tail := (self replyTo: (self referencesRequest: 'code.implementors' selector: 'printOn:' with: { 'from'. (result at: 'total') + 1 })) at: 'result'.
	self assert: #() asArray equals: (tail at: 'methods').
	self assert: (result at: 'total') equals: (tail at: 'total').
	self assert: ((self addressesIn: (self references: 'code.implementors' of: 'new')) includes: 'OrderedCollection class new').
	none := (self replyTo: (self referencesRequest: 'code.implementors' selector: 'toolNoSuchSelectorAnywhere' with: #())) at: 'result'.
	self assert: 0 equals: (none at: 'total').
	self assert: #() asArray equals: (none at: 'methods').
	self assert: 'ordinary' equals: (none at: 'kind').
	{ self referencesRequest: 'code.implementors' selector: nil with: #().
	  self referencesRequest: 'code.implementors' selector: '' with: #().
	  self referencesRequest: 'code.senders' selector: 'printOn:' with: #('from' 0).
	  self referencesRequest: 'code.implementors' selector: 'printOn:' with: #('from' 'one').
	  self referencesRequest: 'code.senders' selector: 'printOn:' with: #('limit' 0).
	  self referencesRequest: 'code.implementors' selector: 'printOn:' with: { 'limit'. ToolSession methodListLimitMaximum + 1 } } do: [ :request |
		self assert: 'badRequest' equals: (((self replyTo: request) at: 'error') at: 'tag') ]
]

{ #category : #'tests - references' }
ToolSessionTest >> testTheImplementorsAreExactAfterEveryInstallationAndRemoval [
	"ADR-022 J row 7 (slice WS-E9.1), the index live: a method installed and removed — through code.save and code.removeMethod, the manager's own changes, which it enters in place without a walk (PackageManager selectorIndexBuilds unchanged), and behind every session's back, a direct addSelector:withMethod: and removeSelector: on the class side, which the next query's walk finds (one walk each) — and code.implementors exact after each: the instance side before the class side, the package and the protocol of the method."
	| var result var builds |
	[ self assert: 0 equals: ((self references: 'code.implementors' of: 'toolIndexed') at: 'total').
	builds := PackageManager selectorIndexBuilds.
	self replyTo: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolIndexed ^ 1' category: 'checks' epoch: nil).
	result := self references: 'code.implementors' of: 'toolIndexed'.
	self assert: #('ToolSessionEditFixture instance toolIndexed') asArray equals: (self addressesIn: result).
	self assert: 'checks' equals: (((result at: 'methods') at: 1) at: 'protocol').
	self assert: 'Web-Tools' equals: (((result at: 'methods') at: 1) at: 'package').
	self assert: builds equals: PackageManager selectorIndexBuilds.
	self install: 'toolIndexed ^ 2' in: ToolSessionEditFixture class.
	self assert: #('ToolSessionEditFixture instance toolIndexed' 'ToolSessionEditFixture class toolIndexed') asArray equals: (self addressesIn: (self references: 'code.implementors' of: 'toolIndexed')).
	self assert: builds + 1 equals: PackageManager selectorIndexBuilds.
	builds := PackageManager selectorIndexBuilds.
	self replyTo: '{"id": 2, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "toolIndexed"}}'.
	self assert: #('ToolSessionEditFixture class toolIndexed') asArray equals: (self addressesIn: (self references: 'code.implementors' of: 'toolIndexed')).
	self assert: builds equals: PackageManager selectorIndexBuilds.
	ToolSessionEditFixture class removeSelector: #toolIndexed.
	result := self references: 'code.implementors' of: 'toolIndexed'.
	self assert: 0 equals: (result at: 'total').
	self assert: #() asArray equals: (result at: 'methods').
	self assert: builds + 1 equals: PackageManager selectorIndexBuilds ]
		ensure: [
			self removeSelector: #toolIndexed from: ToolSessionEditFixture.
			self removeSelector: #toolIndexed from: ToolSessionEditFixture class ]
]

{ #category : #'tests - references' }
ToolSessionTest >> testAnswersTheSendersOfASelectorThroughItsBlocks [
	"code.senders (ADR-022 J row 7; slice WS-E9.1): the methods whose literal frame, or one of their blocks', holds the selector — PackageManager sendersOf: —, sorted by class, side and selector: a method sending it from a block (its CompiledBlock's literals, not the method's own) and one sending it from its own frame are found, a class-side one too, and one holding the Symbol only inside a literal Array is not (data); installed and removed while the index is live, the answer is exact after each. The test spells the selector as a String it makes a Symbol of, so that its own frame holds none."
	| sent var result |
	sent := ('toolIndexed' , 'Sent') asSymbol.
	[ self install: 'toolSenderInBlock ^ #(1 2) collect: [ :each | each toolIndexedSent ]' in: ToolSessionEditFixture.
	self install: 'toolSenderInFrame ^ self toolIndexedSent' in: ToolSessionEditFixture.
	self install: 'toolSenderOnClassSide ^ self new toolIndexedSent' in: ToolSessionEditFixture class.
	self install: 'toolSenderInArray ^ #(#toolIndexedSent)' in: ToolSessionEditFixture.
	self assert: (self literalFramesOf: (ToolSessionEditFixture >> #toolSenderInBlock) include: sent).
	self deny: ((ToolSessionEditFixture >> #toolSenderInBlock) literals includes: sent).
	result := self references: 'code.senders' of: 'toolIndexedSent'.
	self assert: #('ToolSessionEditFixture instance toolSenderInBlock' 'ToolSessionEditFixture instance toolSenderInFrame' 'ToolSessionEditFixture class toolSenderOnClassSide') asArray equals: (self addressesIn: result).
	self assert: 'ordinary' equals: (result at: 'kind').
	self assert: (result at: 'note') isNil.
	self assert: 3 equals: (result at: 'total').
	self assert: 'checks' equals: (((result at: 'methods') at: 1) at: 'protocol').
	self replyTo: '{"id": 2, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "toolSenderInBlock"}}'.
	self assert: #('ToolSessionEditFixture instance toolSenderInFrame' 'ToolSessionEditFixture class toolSenderOnClassSide') asArray equals: (self addressesIn: (self references: 'code.senders' of: 'toolIndexedSent')) ]
		ensure: [
			#(#toolSenderInBlock #toolSenderInFrame #toolSenderInArray) do: [ :each | self removeSelector: each from: ToolSessionEditFixture ].
			self removeSelector: #toolSenderOnClassSide from: ToolSessionEditFixture class ]
]

{ #category : #'tests - references' }
ToolSessionTest >> testNamesTheSpecialAndTheInlinedSelectors [
	"code.senders and code.implementors name a selector the compiler does not send through a literal (ADR-022 J row 7; slice WS-E9.1): kind special for one of the fourteen the instruction sendSpecial sends (Bytecodes specialSelectors), inlined for one it compiles inline where a literal block is its receiver or argument (ToolSession inlinedSelectors), each with its note; ifTrue:'s implementors are True's and False's all the same. A request the manager cannot be asked — inside a transaction — is refused with TransactionEffectError."
	| var result session replies |
	result := self references: 'code.senders' of: 'ifTrue:'.
	self assert: 'inlined' equals: (result at: 'kind').
	self assert: ((result at: 'note') includesSubstring: 'inlines #ifTrue:').
	result := self references: 'code.senders' of: 'ifNotNil:'.
	self assert: 'inlined' equals: (result at: 'kind').
	self assert: ((result at: 'note') includesSubstring: 'inlines #ifNotNil:').
	result := self references: 'code.implementors' of: 'ifTrue:'.
	self assert: 'inlined' equals: (result at: 'kind').
	self assert: ((self addressesIn: result) includes: 'True instance ifTrue:').
	self assert: ((self addressesIn: result) includes: 'False instance ifTrue:').
	result := self references: 'code.senders' of: '=='.
	self assert: 'special' equals: (result at: 'kind').
	self assert: ((result at: 'note') includesSubstring: 'sendSpecial').
	"A protected selector (§1.7.4) is understood and has no implementor; = has those of identity classes."
	#('==' '~~' '~=' 'identityHash') do: [ :selector |
		result := self references: 'code.implementors' of: selector.
		self assert: 0 equals: (result at: 'total').
		self assert: ((result at: 'note') includesSubstring: 'no class defines it') ].
	result := self references: 'code.implementors' of: '='.
	self assert: ((self addressesIn: result) includes: 'IdentityObject instance =').
	self assert: ((result at: 'note') includesSubstring: 'only between two identity objects').
	self assert: 'special' equals: ((self references: 'code.implementors' of: '+') at: 'kind').
	self assert: 'ordinary' equals: ((self references: 'code.implementors' of: 'printString') at: 'kind').
	connection := RecordingConnection new.
	session := ToolSession on: connection.
	connection queue: (self referencesRequest: 'code.implementors' selector: 'printOn:' with: #()).
	connection queue: (self referencesRequest: 'code.senders' selector: 'printOn:' with: #()).
	Transaction atomic: [ session step; step ].
	replies := connection sentObjects.
	self assert: 2 equals: replies size.
	replies do: [ :reply |
		self assert: 'refused' equals: ((reply at: 'error') at: 'tag').
		self assert: 'TransactionEffectError' equals: ((reply at: 'error') at: 'reason') ]
]

{ #category : #'tests - references' }
ToolSessionTest >> testInlinedSelectorsAreTheCompilersInlineForms [
	"ToolSession inlinedSelectors is the code generator's list (slice WS-E9.1; since slice WS-K90's review equal to CodeGenerator class >> inlinedSelectors, outside which the generator inlines nothing): each selector's inline form — a literal block where the form takes one —, compiled in the image (Compiler compile:in:classified:, nothing installed), leaves no literal of it in the method's frame or its blocks', where the same selector sent to a variable is in the frame; and the special selectors are the fourteen of sendSpecial."
	| inline sent |
	inline := Dictionary new.
	inline
		at: #ifTrue: put: 'p: x ^ x ifTrue: [ 1 ]';
		at: #ifFalse: put: 'p: x ^ x ifFalse: [ 1 ]';
		at: #ifTrue:ifFalse: put: 'p: x ^ x ifTrue: [ 1 ] ifFalse: [ 2 ]';
		at: #ifFalse:ifTrue: put: 'p: x ^ x ifFalse: [ 1 ] ifTrue: [ 2 ]';
		at: #and: put: 'p: x ^ x and: [ true ]';
		at: #or: put: 'p: x ^ x or: [ false ]';
		at: #whileTrue: put: 'p: x | var n | n := 0. [ n < x ] whileTrue: [ n := n + 1 ]. ^ n';
		at: #whileFalse: put: 'p: x | var n | n := 0. [ n >= x ] whileFalse: [ n := n + 1 ]. ^ n';
		at: #whileTrue put: 'p: x | var n | n := 0. [ n := n + 1. n < x ] whileTrue. ^ n';
		at: #whileFalse put: 'p: x | var n | n := 0. [ n := n + 1. n >= x ] whileFalse. ^ n';
		at: #repeat put: 'p: x | var n | n := 0. [ n := n + 1. n >= x ifTrue: [ ^ n ] ] repeat';
		at: #to:do: put: 'p: x | var n | n := 0. 1 to: x do: [ :i | n := n + i ]. ^ n';
		at: #to:by:do: put: 'p: x | var n | n := 0. x to: 1 by: -1 do: [ :i | n := n + i ]. ^ n';
		at: #ifNil: put: 'p: x ^ x ifNil: [ 1 ]';
		at: #ifNotNil: put: 'p: x ^ x ifNotNil: [ :a | a ]';
		at: #ifNil:ifNotNil: put: 'p: x ^ x ifNil: [ 1 ] ifNotNil: [ :a | a ]';
		at: #ifNotNil:ifNil: put: 'p: x ^ x ifNotNil: [ :a | a ] ifNil: [ 1 ]'.
	sent := Dictionary new.
	sent
		at: #ifTrue: put: 'p: x q: y ^ x ifTrue: y';
		at: #ifFalse: put: 'p: x q: y ^ x ifFalse: y';
		at: #ifTrue:ifFalse: put: 'p: x q: y ^ x ifTrue: y ifFalse: y';
		at: #ifFalse:ifTrue: put: 'p: x q: y ^ x ifFalse: y ifTrue: y';
		at: #and: put: 'p: x q: y ^ x and: y';
		at: #or: put: 'p: x q: y ^ x or: y';
		at: #whileTrue: put: 'p: x q: y ^ x whileTrue: y';
		at: #whileFalse: put: 'p: x q: y ^ x whileFalse: y';
		at: #whileTrue put: 'p: x q: y ^ x whileTrue';
		at: #whileFalse put: 'p: x q: y ^ x whileFalse';
		at: #repeat put: 'p: x q: y ^ x repeat';
		at: #to:do: put: 'p: x q: y ^ 1 to: x do: y';
		at: #to:by:do: put: 'p: x q: y ^ x to: 1 by: -1 do: y';
		at: #ifNil: put: 'p: x q: y ^ x ifNil: y';
		at: #ifNotNil: put: 'p: x q: y ^ x ifNotNil: y';
		at: #ifNil:ifNotNil: put: 'p: x q: y ^ x ifNil: y ifNotNil: y';
		at: #ifNotNil:ifNil: put: 'p: x q: y ^ x ifNotNil: y ifNil: y'.
	self assert: (ToolSession inlinedSelectors asArray sorted: [ :a :b | a <= b ]) equals: (inline keys asArray sorted: [ :a :b | a <= b ]).
	"Complete, not only right: the code generator's own list, outside which it inlines nothing (slice WS-K90's review)."
	self assert: (ToolSession inlinedSelectors asArray sorted: [ :a :b | a <= b ]) equals: (CodeGenerator inlinedSelectors asArray sorted: [ :a :b | a <= b ]).
	ToolSession inlinedSelectors do: [ :selector |
		self deny: (self literalFramesOf: (Compiler compile: (inline at: selector) in: ToolSessionEditFixture classified: #checks) include: selector) description: selector printString , ' is sent where the compiler should inline it'.
		self assert: (self literalFramesOf: (Compiler compile: (sent at: selector) in: ToolSessionEditFixture classified: #checks) include: selector) description: selector printString , ' sent to a variable is not in the frame' ].
	self assert: #(#+ #- #* #/ #// #\\ #< #> #<= #>= #= #~= #== #~~) equals: Bytecodes specialSelectors
]

{ #category : #'support - cuts' }
ToolSessionTest >> spawnSource: aName [
	"The source of an evaluation that spawns a ToolSessionActorFixture named aName and answers its ActorControl (Actor spawn:'s answer)."
	^ 'Actor spawn: ToolSessionActorFixture with: (ActorSpec build: [ :spec | spec name: ''', aName, '''; arguments: (SharedStorage size: 2 initial: 0) ])'
]

{ #category : #'support - cuts' }
ToolSessionTest >> actorRowNamed: aName in: aResult [
	"The row of the lifecycle.actors result aResult whose actor is named aName, or nil."
	^ (aResult at: 'actors') detect: [ :each | (each at: 'name') = aName ] ifNone: [ nil ]
]

{ #category : #'support - cuts' }
ToolSessionTest >> actorRecordNamed: aName [
	"The RuntimeDiagnostics actors record of the actor named aName, or nil."
	^ RuntimeDiagnostics actors detect: [ :row | (row at: 1) = aName ] ifNone: [ nil ]
]

{ #category : #'tests - cuts' }
ToolSessionTest >> testAnswersTheWorkersAsCountsOnly [
	"diag.workers (ADR-021 D.7, ADR-022 J row 9; slice WS-E9.2; section 31): RuntimeDiagnostics workers under its names — the executor, its worker threads, the busy ones (this test's own process among them: it runs while it asks), those running a speculative attempt, the idle ones polling and asleep, and the same counts per pool —, counts only: every value but the executor's and the pools' names an Integer, no pid, no worker identity; the pools' counts sum to the totals."
	| result pools |
	result := (self replyTo: '{"id": 1, "op": "diag.workers", "args": {}}') at: 'result'.
	self assert: #('attempts' 'busy' 'executor' 'pools' 'sleeping' 'spinning' 'total') asArray equals: (self keysOf: result).
	self assert: (#('reference' 'parallel') includes: (result at: 'executor')).
	self assert: (result at: 'total') >= 1.
	self assert: ((result at: 'busy') between: 1 and: (result at: 'total')).
	self assert: (result at: 'attempts') <= (result at: 'busy').
	(result at: 'executor') = 'reference' ifTrue: [ self assert: 1 equals: (result at: 'total') ].
	pools := result at: 'pools'.
	self assert: 'default' equals: (pools first at: 'pool').
	pools do: [ :each |
		self assert: #('attempts' 'busy' 'pool' 'sleeping' 'spinning' 'workers') asArray equals: (self keysOf: each).
		#('attempts' 'busy' 'sleeping' 'spinning' 'workers') do: [ :key | self assert: (each at: key) isInteger ] ].
	#('total' 'busy' 'attempts' 'sleeping') with: #('workers' 'busy' 'attempts' 'sleeping') do: [ :total :key |
		self assert: (result at: total) equals: (pools inject: 0 into: [ :sum :each | sum + (each at: key) ]) ]
]

{ #category : #'tests - level 0' }
ToolSessionTest >> testAnswersLevelZeroAsCountsOnly [
	"diag.levelZero (ADR-022 N.1, N.3; slice WS-E9.2; section 31, section 21.6): RuntimeDiagnostics levelZero under its fifteen names — the session's mode as levelZeroMode answers it (restricted under manytalk --level0, disabled otherwise), then fourteen counts, each a non-negative Integer —, the drops by cause summing to the drops, the attempts accepted or dropped at most the attempts issued; a session without the flag counts nothing. Since slice M9.0 (ADR-028 R.1) under twenty-nine names, broader Level 0's chain counts after the fifteen, the mode broad under manytalk --level0=broad."
	| result counts |
	result := (self replyTo: '{"id": 1, "op": "diag.levelZero", "args": {}}') at: 'result'.
	self
		assert: #('accepted' 'attempts' 'candidates' 'dropped' 'droppedByCancellation' 'droppedByEpoch' 'droppedByException' 'droppedByGuard' 'droppedByPressure' 'helped' 'liveAttempts' 'mode' 'recovered' 'recoveredByAuthority' 'recoveredByCancellation' 'recoveredByDrop' 'recoveredByEpoch' 'recoveredByExhaustion' 'recoveredByInterference' 'released' 'resolvedAtPickEnd' 'resolvedByStepBound' 'rewinds' 'segments' 'sharedReads' 'sharedWrites' 'storesLogged' 'suppressed' 'waited' 'writesReleased') asArray
		equals: (self keysOf: result).
	self assert: RuntimeDiagnostics levelZeroMode asString equals: (result at: 'mode').
	counts := ToolSession levelZeroFieldNames allButFirst collect: [ :key | result at: key ].
	self assert: (counts allSatisfy: [ :each | each isInteger and: [ each >= 0 ] ]).
	self
		assert: (result at: 'dropped')
		equals: (#('droppedByGuard' 'droppedByException' 'droppedByEpoch' 'droppedByCancellation' 'droppedByPressure')
			inject: 0
			into: [ :sum :key | sum + (result at: key) ]).
	self assert: (result at: 'accepted') + (result at: 'dropped') <= (result at: 'attempts').
	(result at: 'mode') = 'disabled' ifTrue: [ self assert: (counts allSatisfy: [ :each | each = 0 ]) ]
]

{ #category : #'tests - level 0' }
ToolSessionTest >> testCountsTheLevelZeroAttemptsApart [
	"ADR-022 N.1, N.3 (slice WS-E9.2; describeAttempt:, attemptsAnswerOver:limitedTo:): a speculative attempt's record of RuntimeDiagnostics attempts — a transaction's seventeen elements, then kind, class, selector and slot, as slice WS-L1.2 lists them — is read under attemptFieldNames beside a transaction's, which has no kind; the answer counts the Level 0 attempts apart (level0, level0ByState), byState and retries counting the transaction alone, total every record, and the bound applies to them all in the tree's order."
	| session records answer transaction level0 |
	session := ToolSession on: connection.
	records := session treeOf: ({
		{ 40. 'held'. 1. #parked. #checkpoint. 1. 1. 2. 0. 0. nil. nil. nil. nil. nil. nil. nil }.
		{ 41. 'issuer'. 0. #issued. nil. 0. 0. 0. 0. 0. nil. nil. nil. nil. nil. nil. nil. #level0. 'Level0Fixture'. #sumTo:. 0 }.
		{ 41. 'issuer'. 0. #running. nil. 0. 0. 0. 0. 0. nil. nil. nil. nil. nil. nil. nil. #level0. 'Level0Fixture class'. #fixture. 1 } }
			collect: [ :each | session describeAttempt: each ]).
	answer := session attemptsAnswerOver: records limitedTo: 2.
	self assert: { 3. 2. 1. 0. 0 } equals: { answer at: 'total'. answer at: 'level0'. answer at: 'retries'. answer at: 'families'. answer at: 'members' }.
	self assert: #('parked') asArray equals: (self keysOf: (answer at: 'byState')).
	self assert: #('issued' 'running') asArray equals: (self keysOf: (answer at: 'level0ByState')).
	self assert: #(1 1) asArray equals: (#('issued' 'running') collect: [ :key | (answer at: 'level0ByState') at: key ]).
	self assert: #('held' 'issuer') asArray equals: ((answer at: 'attempts') collect: [ :each | each at: 'name' ]).
	transaction := (answer at: 'attempts') first.
	self deny: (transaction includesKey: 'kind').
	self deny: (session isLevelZeroAttempt: transaction).
	level0 := (answer at: 'attempts') last.
	self assert: (session isLevelZeroAttempt: level0).
	self assert: 22 equals: level0 size.
	self assert: { 41. 'issued'. 'level0'. 'Level0Fixture'. 'sumTo:'. 0. 0 }
		equals: { level0 at: 'pid'. level0 at: 'state'. level0 at: 'kind'. level0 at: 'class'. level0 at: 'selector'. level0 at: 'slot'. level0 at: 'depth' }.
	self assert: (#('waitKind' 'parent' 'member' 'family') allSatisfy: [ :key | (level0 at: key) isNil ]).
	self assert: 'Level0Fixture class' equals: (records last at: 'class')
]

{ #category : #'tests - cuts' }
ToolSessionTest >> testCountsTheWorkersOfAParallelCollect [
	"The Workers column (the owner's decision D43; ADR-022 L.5 as amended; slice WS-E9.2): diag.processes counts, for each process, the workers running it, its speculative attempts and the members of its structured operations — here a future named toolCollector whose parallelCollect: has three members spinning until the test lets them go —, workers the sum of workerParts { running, attempts, members }. This test's process is running and counts one worker of its own. Under the parallel executor with workers to spare the members run while the test asks: the collector, waiting on its operation, counts each running member, every running member counts its own worker and is listed with its name and steps although its worker holds it; under the reference executor only the asking process runs, and no member is counted."
	| flag task var own var collector var members parallel |
	flag := SharedStorage size: 1 initial: 0.
	task := [ Processor activeProcess name: 'toolCollector'.
		(1 to: 3) parallelCollect: [ :i |
			Processor activeProcess name: 'toolMember ', i printString.
			[ (flag at: 1) = 0 ] whileTrue: [ ].
			i ].
		#collected ] future.
	parallel := (RuntimeDiagnostics workers at: 1) == #parallel and: [ (RuntimeDiagnostics workers at: 2) >= 2 ].
	[ 1 to: 2000 do: [ :attempt | | result counted named |
		result := ((self replyTo: '{"id": 1, "op": "diag.processes", "args": {}}') at: 'result') at: 'processes'.
		own := result first.
		collector := result detect: [ :row | (row at: 'name') = 'toolCollector' ] ifNone: [ nil ].
		members := result select: [ :row | ((row at: 'name') ifNil: [ '' ]) beginsWith: 'toolMember' ].
		result do: [ :row | | parts |
			parts := row at: 'workerParts'.
			self assert: (row at: 'workers') equals: (parts at: 'running') + (parts at: 'attempts') + (parts at: 'members') ].
		counted := collector isNil ifTrue: [ 0 ] ifFalse: [ (collector at: 'workerParts') at: 'members' ].
		named := (members select: [ :row | (row at: 'state') = 'running' and: [ (row at: 'workers') = 1 ] ]) size.
		"Under the parallel executor a reading in which the collector counts members and every member
		counted has named itself — a member counts from its first instruction, its name a little later
		—; under the reference executor one in which the three members exist."
		(collector notNil and: [ parallel
				ifTrue: [ counted >= 1 and: [ named = counted ] ]
				ifFalse: [ members size = 3 ] ])
			ifTrue: [ ^ self assertCollector: collector members: members own: own parallel: parallel flag: flag task: task ].
		Processor yield ] ]
		ensure: [ flag at: 1 put: 1 ].
	self fail: 'the collector''s members were never seen'
]

{ #category : #'support - cuts' }
ToolSessionTest >> assertCollector: aCollectorRow members: someMemberRows own: anOwnRowOrNil parallel: aBoolean flag: aFlag task: aTask [
	"The checks of testCountsTheWorkersOfAParallelCollect on one diag.processes answer; the members are released and the collection's answer awaited."
	| running |
	running := someMemberRows select: [ :row | (row at: 'state') = 'running' and: [ (row at: 'workers') = 1 ] ].
	aFlag at: 1 put: 1.
	self assert: #collected equals: aTask value.
	self assert: anOwnRowOrNil notNil.
	self assert: 'running' equals: (anOwnRowOrNil at: 'state').
	self assert: 1 equals: ((anOwnRowOrNil at: 'workerParts') at: 'running').
	self assert: 0 equals: ((aCollectorRow at: 'workerParts') at: 'running').
	aBoolean
		ifTrue: [
			self assert: running notEmpty.
			self assert: running size equals: ((aCollectorRow at: 'workerParts') at: 'members').
			running do: [ :row |
				self assert: 1 equals: (row at: 'workers').
				self assert: ((row at: 'name') beginsWith: 'toolMember').
				self assert: (row at: 'steps') > 0 ] ]
		ifFalse: [
			self assert: 0 equals: (aCollectorRow at: 'workers').
			self assert: running isEmpty ]
]

{ #category : #'tests - cuts' }
ToolSessionTest >> testListsTheActorsItsEvaluationsAnswerAndClosesAnIdleOne [
	"lifecycle.actors and lifecycle.closeActor (ADR-021 D.7 as ADR-022 J row 9 ships it; slice WS-E9.2; section 15.7): a session keeps the actors its evaluations answer — Actor spawn:'s ActorControl, its reference taken in the evaluating process, the control's principal, and an ActorReference it is handed (the Transcript service's) — and lists them newest first as their holders see them: name, role kept, state, no turn while idle, whether it holds the control and may close it, and why not. lifecycle.closeActor closes the idle actor through its control — terminated at once, the row saying so afterwards, a second close refused (ActorUnavailable) — and refuses before any effect the actor it holds only a reference to (OwnershipError: the Transcript service goes on), an unknown ref (notFound) and a missing one (badRequest)."
	| session result var idle transcript closed again refused |
	session := ToolSession on: connection.
	self assert: 'ActorControl' equals: ((self evaluate: (self spawnSource: 'toolKeptIdle') in: session) at: 'className').
	self assert: 'ActorReference' equals: ((self evaluate: 'Transcript service' in: session) at: 'className').
	self waitUntil: [ ((self actorRecordNamed: 'toolKeptIdle') at: 3) isNil ].
	result := (self ask: session op: 'lifecycle.actors' args: Dictionary new) at: 'result'.
	self assert: #('actors' 'kept' 'limit') asArray equals: (self keysOf: result).
	self assert: { 2. ToolSession keptActorsLimit } equals: { result at: 'kept'. result at: 'limit' }.
	self assert: #('Transcript' 'toolKeptIdle') asArray equals: ((result at: 'actors') collect: [ :each | each at: 'name' ]).
	idle := self actorRowNamed: 'toolKeptIdle' in: result.
	self assert: #('closable' 'control' 'name' 'reason' 'ref' 'role' 'state' 'turn') asArray equals: (self keysOf: idle).
	self assert: { 'kept'. 'accepting'. nil. true. true. nil }
		equals: { idle at: 'role'. idle at: 'state'. idle at: 'turn'. idle at: 'control'. idle at: 'closable'. idle at: 'reason' }.
	transcript := self actorRowNamed: 'Transcript' in: result.
	self assert: { false. false } equals: { transcript at: 'control'. transcript at: 'closable' }.
	self assert: ((transcript at: 'reason') includesSubstring: 'only the process that spawned it').
	refused := self ask: session op: 'lifecycle.closeActor' args: (self args: { 'ref'. transcript at: 'ref' }).
	self assert: { 'refused'. 'OwnershipError' } equals: { (refused at: 'error') at: 'tag'. (refused at: 'error') at: 'reason' }.
	self assert: Transcript service isAccepting.
	closed := (self ask: session op: 'lifecycle.closeActor' args: (self args: { 'ref'. idle at: 'ref' })) at: 'result'.
	self assert: { idle at: 'ref'. 'terminated' } equals: { closed at: 'ref'. closed at: 'state' }.
	again := self ask: session op: 'lifecycle.closeActor' args: (self args: { 'ref'. idle at: 'ref' }).
	self assert: { 'refused'. 'ActorUnavailable' } equals: { (again at: 'error') at: 'tag'. (again at: 'error') at: 'reason' }.
	idle := self actorRowNamed: 'toolKeptIdle' in: ((self ask: session op: 'lifecycle.actors' args: Dictionary new) at: 'result').
	self assert: { 'terminated'. false } equals: { idle at: 'state'. idle at: 'closable' }.
	self assert: 'notFound' equals: (((self ask: session op: 'lifecycle.closeActor' args: (self args: #('ref' 999))) at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((self ask: session op: 'lifecycle.closeActor' args: Dictionary new) at: 'error') at: 'tag')
]

{ #category : #'tests - cuts' }
ToolSessionTest >> testClosesABusyActorWhoseTurnThenSettles [
	"lifecycle.closeActor of a busy actor (section 15.7, ADR-017 E.2; slice WS-E9.2): the actor an evaluation spawned runs a turn that waits — on a future held at a checkpoint —, so lifecycle.actors names that turn's pid; closing it answers closing — or terminated, when the turn has settled meanwhile —, the active turn's cancellation requested, and the actor terminates once the turn has settled; lifecycle.actors then lists it terminated, not closable. Actor spawn: answers once it has started the actor's init turn (ADR-017 E.1), and a message accepted before that turn ends queues behind it (section 15.3: turns start in acceptance order), so the waitOn: turn is the active one only once nothing is queued: the script holds the init turn at its end until waitOn: is queued, while lifecycle.actors names the init turn's pid, and the test then waits for an active turn with nothing queued (slice WS-K16: taking the first active turn for waitOn:'s read the init turn's pid now and then under the parallel executor)."
	| session script var row var initRow var closed var reference var initRecord var record var turn |
	session := ToolSession on: connection.
	script := self holding: #toolBusyActorHeld until: #toolBusyActorNever.
	script checkpoint: #actorTurnEnded for: 'toolKeptBusy' occurrence: 1.
	script checkpoint: #toolBusyActorQueued.
	script order: #toolBusyActorQueued before: #actorTurnEnded.
	self runSchedule: script during: [
		self evaluate: (self spawnSource: 'toolKeptBusy') in: session.
		reference := (session keptActors detect: [ :each | (each at: 2) name = 'toolKeptBusy' ]) at: 2.
		reference send: #waitOn: with: [ Checkpoint reach: #toolBusyActorHeld. #released ] future.
		initRecord := self actorRecordNamed: 'toolKeptBusy'.
		initRow := self actorRowNamed: 'toolKeptBusy' in: ((self ask: session op: 'lifecycle.actors' args: Dictionary new) at: 'result').
		Checkpoint reach: #toolBusyActorQueued.
		self waitUntil: [
			record := self actorRecordNamed: 'toolKeptBusy'.
			(record at: 3) notNil and: [ (record at: 4) = 0 ] ].
		"The future may still have its first step before it, and a future that is cancelled there never reaches its checkpoint."
		self waitUntil: [ (script remaining includes: #toolBusyActorHeld) not ].
		turn := record at: 3.
		row := self actorRowNamed: 'toolKeptBusy' in: ((self ask: session op: 'lifecycle.actors' args: Dictionary new) at: 'result').
		closed := (self ask: session op: 'lifecycle.closeActor' args: (self args: { 'ref'. row at: 'ref' })) at: 'result'.
		self waitUntil: [ reference isTerminated ].
		Checkpoint reach: #toolBusyActorNever ].
	"While the init turn runs: active, waitOn: queued behind it, no turn ended; the row names it."
	self assert: (initRecord at: 3) isInteger.
	self assert: { 1. 0 } equals: { initRecord at: 4. initRecord at: 7 }.
	self assert: (initRecord at: 3) equals: (initRow at: 'turn').
	"Then waitOn:'s turn, after the init turn ended: another pid, the one the row names."
	self assert: 1 equals: (record at: 7).
	self deny: turn = (initRecord at: 3).
	self assert: { 'accepting'. true } equals: { row at: 'state'. row at: 'closable' }.
	self assert: turn isInteger.
	self assert: turn equals: (row at: 'turn').
	"closing while the turn settles; terminated when it settled before the close answered (the
	close's checkpoints are seeded yield points of the reference executor)."
	self assert: (#('closing' 'terminated') includes: (closed at: 'state')).
	row := self actorRowNamed: 'toolKeptBusy' in: ((self ask: session op: 'lifecycle.actors' args: Dictionary new) at: 'result').
	self assert: { 'terminated'. nil. false } equals: { row at: 'state'. row at: 'turn'. row at: 'closable' }
]

{ #category : #'tests - cuts' }
ToolSessionTest >> testListsADurableSessionsActorsAndTheTurnsTheyRun [
	"lifecycle.actors of a durable session (slice WS-E9.2; E9.0's note: one actor row with its current turn's pid): the front process answers it while an evaluation runs, listing the session's evaluator actor — its control the front process's, closable never: it closes with its session —, with the pid of the turn its running evaluation is (the pid server.evaluations names), the listener actor by its reference — here a fixture's —, and the actor an earlier evaluation spawned, whose reference the evaluator handed the front process: an evaluation runs in a turn of its own, the control's principal, so no later process may close that actor (section 15.7; ADR-017 E.2) — listed, not closable, and lifecycle.closeActor refuses it (OwnershipError)."
	| session listener var result evaluator var kept var listed var refused |
	connection keepOpen.
	session := self durableSessionOn: connection.
	listener := self fixtureOn: self newLog named: 'toolListenerStandIn'.
	session listener: listener.
	[ self runSchedule: (self holding: #toolDurableActorsHeld until: #toolDurableActorsReleased) during: [
		session announce: false.
		connection queue: (Json render: (Dictionary new
			at: 'id' put: 1;
			at: 'op' put: 'eval.evaluate';
			at: 'args' put: (Dictionary new at: 'source' put: (self spawnSource: 'toolDurableKept'); yourself);
			yourself)).
		self serve: session until: [ (self reply: 1 on: connection) notNil ].
		self serve: session until: [ session keptActors notEmpty ].
		connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "Checkpoint reach: #toolDurableActorsHeld. 1"}}'.
		self serve: session until: [ session evaluationPid notNil ].
		connection queue: '{"id": 3, "op": "lifecycle.actors", "args": {}}'.
		self serve: session until: [ (self reply: 3 on: connection) notNil ].
		result := (self reply: 3 on: connection) at: 'result'.
		listed := session evaluationPid.
		kept := self actorRowNamed: 'toolDurableKept' in: result.
		connection queue: (Json render: (Dictionary new
			at: 'id' put: 4;
			at: 'op' put: 'lifecycle.closeActor';
			at: 'args' put: (Dictionary new at: 'ref' put: (kept at: 'ref'); yourself);
			yourself)).
		self serve: session until: [ (self reply: 4 on: connection) notNil ].
		refused := (self reply: 4 on: connection) at: 'error'.
		Checkpoint reach: #toolDurableActorsReleased.
		self serve: session until: [ (self reply: 2 on: connection) notNil ] ] ]
		ensure: [ session finish ].
	evaluator := self actorRowNamed: session evaluatorName in: result.
	self assert: { 'evaluator'. 'accepting'. true. false. nil }
		equals: { evaluator at: 'role'. evaluator at: 'state'. evaluator at: 'control'. evaluator at: 'closable'. evaluator at: 'ref' }.
	self assert: listed equals: (evaluator at: 'turn').
	self assert: { 'listener'. false } equals: { (self actorRowNamed: 'toolListenerStandIn' in: result) at: 'role'. (self actorRowNamed: 'toolListenerStandIn' in: result) at: 'closable' }.
	self assert: { 'kept'. false. false. 'accepting' }
		equals: { kept at: 'role'. kept at: 'control'. kept at: 'closable'. kept at: 'state' }.
	self assert: ((kept at: 'reason') includesSubstring: 'evaluations run in turns of its evaluator').
	self assert: { 'refused'. 'OwnershipError' } equals: { refused at: 'tag'. refused at: 'reason' }.
	self assert: (kept at: 'ref') isInteger
]

{ #category : #tests }
ToolSessionTest >> testInspectsAClass [
	"A class, one with variables of its own and a metaclass: what each is, no fields and no elements (section 28.1, 28.2)."
	| session |
	session := ToolSession on: connection.
	#('OrderedCollection' 'ClassSideFormsFixture' 'OrderedCollection class') do: [ :source |
		| ref |
		ref := (self evaluate: source in: session) at: 'object'.
		self assert: { source. 'class' } equals: (#('printString' 'kind') asArray collect: [ :key | ((self ask: session op: 'inspect.object' ref: ref) at: 'result') at: key ]).
		self assert: #() asArray equals: ((self ask: session op: 'inspect.fields' ref: ref) at: 'result').
		self assert: 0 equals: (((self ask: session op: 'inspect.elements' args: (self args: { 'ref'. ref })) at: 'result') at: 'size') ]
]

{ #category : #'tests - cuts' }
ToolSessionTest >> testPagesTheIndexedElements [
	"inspect.elements { ref, from?, limit? } (ADR-021 D.3; slice WS-E9.2, the paging the owner cut from 0.1): the indexed elements of an inspected object a page at a time through basicSize and basicAt:, under the session's authority — the first page (elementsPageDefault elements from 1), a page past it (from 257: the 44 left of 300), none past the end —, each element described as a field is, an element with state with a handle of its own, an immediate without; a protocol object and an object without indexed slots answer size 0; the refusals — from below 1, a limit beyond elementsPageMaximum — are badRequests, an unknown ref notFound."
	| session ref first later beyond nested element var future |
	session := ToolSession on: connection.
	ref := (self evaluate: '(1 to: 300) asArray' in: session) at: 'object'.
	first := (self ask: session op: 'inspect.elements' args: (self args: { 'ref'. ref })) at: 'result'.
	self assert: #('elements' 'from' 'limit' 'ref' 'size') asArray equals: (self keysOf: first).
	self assert: { ref. 300. 1. ToolSession elementsPageDefault. ToolSession elementsPageDefault }
		equals: { first at: 'ref'. first at: 'size'. first at: 'from'. first at: 'limit'. (first at: 'elements') size }.
	self assert: { 1. '1'. 'SmallInteger'. true. '1' }
		equals: { (first at: 'elements') first at: 'index'. (first at: 'elements') first at: 'printString'. (first at: 'elements') first at: 'className'. (first at: 'elements') first at: 'readable'. (first at: 'elements') first at: 'name' }.
	self deny: ((first at: 'elements') first includesKey: 'ref').
	later := (self ask: session op: 'inspect.elements' args: (self args: { 'ref'. ref. 'from'. 257. 'limit'. 50 })) at: 'result'.
	self assert: 44 equals: (later at: 'elements') size.
	self assert: { 257. 300 } equals: { (later at: 'elements') first at: 'index'. (later at: 'elements') last at: 'index' }.
	self assert: '300' equals: ((later at: 'elements') last at: 'printString').
	beyond := (self ask: session op: 'inspect.elements' args: (self args: { 'ref'. ref. 'from'. 301 })) at: 'result'.
	self assert: #() asArray equals: (beyond at: 'elements').
	nested := (self evaluate: '{ OrderedCollection new. 7 }' in: session) at: 'object'.
	element := ((self ask: session op: 'inspect.elements' args: (self args: { 'ref'. nested })) at: 'result') at: 'elements'.
	self assert: 2 equals: element size.
	self assert: 'OrderedCollection' equals: (element first at: 'className').
	self assert: (element first at: 'ref') isInteger.
	self assert: 'OrderedCollection' equals: (((self ask: session op: 'inspect.object' ref: (element first at: 'ref')) at: 'result') at: 'className').
	self deny: (element last includesKey: 'ref').
	future := (self evaluate: '[ 3 ] future' in: session) at: 'object'.
	self assert: 0 equals: (((self ask: session op: 'inspect.elements' args: (self args: { 'ref'. future })) at: 'result') at: 'size').
	self assert: 'badRequest' equals: (((self ask: session op: 'inspect.elements' args: (self args: { 'ref'. ref. 'from'. 0 })) at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((self ask: session op: 'inspect.elements' args: (self args: { 'ref'. ref. 'limit'. ToolSession elementsPageMaximum + 1 })) at: 'error') at: 'tag').
	self assert: 'notFound' equals: (((self ask: session op: 'inspect.elements' args: (self args: #('ref' 9999))) at: 'error') at: 'tag')
]

{ #category : #'support - menus' }
ToolSessionTest >> findClass: aPattern with: anArray [
	"The reply of code.findClass for aPattern (no pattern when nil), with the further arguments { key. value ... } of anArray."
	| args |
	args := self args: anArray.
	aPattern isNil ifFalse: [ args at: 'pattern' put: aPattern ].
	^ self replyTo: (Json render: (Dictionary new at: 'id' put: 1; at: 'op' put: 'code.findClass'; at: 'args' put: args; yourself))
]

{ #category : #'support - menus' }
ToolSessionTest >> foundIn: aResult [
	"The classes of a code.findClass result as 'Name Package match' Strings, in their order."
	^ ((aResult at: 'classes') collect: [ :row | (row at: 'name') , ' ' , (row at: 'package') , ' ' , (row at: 'match') ]) asArray
]

{ #category : #'tests - menus' }
ToolSessionTest >> testAClassIsFoundInAnyCaseOfAnyLetter [
	"The pattern and the names are compared character by character in one case: a text made small at once ends a Greek word with another sigma, and may have another length."
	| session |
	session := ToolSession basicNew.
	{ 'ΟΔΟΣ'. 'οδος'. 'Οδοσ' } do: [ :pattern |
		self assert: (session matchRankOf: #'ΟΔΟΣ' pattern: (session caseless: pattern) parts: (session humpsOf: 'x')) equals: 1 ].
	self assert: (session matchRankOf: #'ÉtéChaud' pattern: (session caseless: 'ÉC') parts: (session humpsOf: 'ÉC')) equals: 3.
	self assert: (session isViewName: 'view-1_a').
	self deny: (session isViewName: 'été')
]

{ #category : #'support - menus' }
ToolSessionTest >> assertMatchesInOrder: aResult [
	"The classes of a code.findClass result come in the order of their match: exact, prefix, capitals, substring."
	| ranks |
	ranks := ((aResult at: 'classes') collect: [ :row | #('exact' 'prefix' 'capitals' 'substring') indexOf: (row at: 'match') ]) asArray.
	self assert: (ranks allSatisfy: [ :each | each > 0 ]).
	2 to: ranks size do: [ :index | self assert: (ranks at: index - 1) <= (ranks at: index) ]
]

{ #category : #'tests - menus' }
ToolSessionTest >> testFindsAClassByPrefixCapitalsAndSubstring [
	"code.findClass { pattern, limit? } (slice WS-E10.1): Find class's matches, case-insensitive — exact, prefix, capitals (each part of the pattern that begins at an uppercase letter begins one of the name's humps, in order: OC, OrdCol and Coll find OrderedCollection), substring —, in that order and then by name, each with the package the browser lists it under; total counts them all, classes holds at most limit of them (findClassLimit by default); the pattern's spaces trimmed, an empty one finding nothing; a retired class — here a removed one — not found; badRequest for a missing or mistyped pattern and a limit out of range."
	| var result var found session package name |
	result := (self findClass: 'OC' with: #()) at: 'result'.
	self assert: #('classes' 'limit' 'pattern' 'total') asArray equals: (self keysOf: result).
	self assert: 'OC' equals: (result at: 'pattern').
	self assert: ToolSession findClassLimit equals: (result at: 'limit').
	found := self foundIn: result.
	self assert: (found includes: 'OrderedCollection Kernel-Collections capitals').
	self assertMatchesInOrder: result.
	self assert: 'OrderedCollection Kernel-Collections exact' equals: (self foundIn: ((self findClass: ' orderedcollection ' with: #()) at: 'result')) first.
	self assert: ((self foundIn: ((self findClass: 'OrdCol' with: #()) at: 'result')) includes: 'OrderedCollection Kernel-Collections capitals').
	result := (self findClass: 'Coll' with: { 'limit'. ToolSession findClassLimitMaximum }) at: 'result'.
	self assertMatchesInOrder: result.
	found := self foundIn: result.
	self assert: (found includes: 'Collection Kernel-Collections prefix').
	self assert: (found includes: 'OrderedCollection Kernel-Collections capitals').
	self assert: (found indexOf: 'Collection Kernel-Collections prefix') < (found indexOf: 'OrderedCollection Kernel-Collections capitals').
	self assert: ((self foundIn: ((self findClass: 'rderedColl' with: #()) at: 'result')) includes: 'OrderedCollection Kernel-Collections substring').
	self assert: ((self foundIn: ((self findClass: 'oc' with: { 'limit'. ToolSession findClassLimitMaximum }) at: 'result')) noneSatisfy: [ :each | each beginsWith: 'OrderedCollection ' ]).
	result := (self findClass: '  ' with: #()) at: 'result'.
	self assert: { ''. 0. #() asArray } equals: { result at: 'pattern'. result at: 'total'. result at: 'classes' }.
	result := (self findClass: 'e' with: #('limit' 3)) at: 'result'.
	self assert: 3 equals: (result at: 'classes') size.
	self assert: (result at: 'total') > 3.
	connection := RecordingConnection new.
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'E101Found') asString.
	self define: (self header: name keys: ', #superclass : #IdentityObject') in: package through: session.
	self assert: { name , ' ' , package , ' exact' } equals: (self foundIn: ((self ask: session op: 'code.findClass' args: (self args: { 'pattern'. name })) at: 'result')).
	self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	self assert: 0 equals: (((self ask: session op: 'code.findClass' args: (self args: { 'pattern'. name })) at: 'result') at: 'total').
	self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }).
	{ self findClass: nil with: #().
	  self findClass: nil with: #('pattern' 7).
	  self findClass: 'OC' with: #('limit' 0).
	  self findClass: 'OC' with: { 'limit'. ToolSession findClassLimitMaximum + 1 } } do: [ :reply |
		self assert: 'badRequest' equals: ((reply at: 'error') at: 'tag') ]
]

{ #category : #'tests - menus' }
ToolSessionTest >> testAnswersTheReferencesToAClassThroughItsBlocks [
	"code.references { name, from?, limit? } (slice WS-E10.1): the methods whose literal frame, or one of their blocks', holds the class's global binding (Smalltalk bindingAt:) — a method naming the class from its own frame, one from a block, one on the class side, one of another class —, sorted by class, side and selector, each the browser's address of the method { class, side, selector, package, protocol }; a method holding only the Symbol of the name refers to nothing. Paged as code.senders is; exact after a method's removal; notFound for a name no class is bound to — an unknown one, the class once removed and no method left that names it: while one does, its method is answered under retired (slice WS-K43) —; badRequest for a missing or empty name and a from or a limit out of range."
	| session package name other var result var rows |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'E101Referred') asString.
	other := ('toolRefers' , name) asSymbol.
	self define: (self header: name keys: ', #superclass : #IdentityObject') in: package through: session.
	[ self install: 'refersInFrame ^ ' , name , ' new' in: (Smalltalk at: name asSymbol).
	self install: 'refersInBlock ^ #(1) collect: [ :each | ' , name , ' ]' in: (Smalltalk at: name asSymbol).
	self install: 'refersOnClassSide ^ ' , name , ' class' in: (Smalltalk at: name asSymbol) class.
	self install: 'namesOnly ^ #' , name in: (Smalltalk at: name asSymbol).
	self install: other asString , ' ^ ' , name , ' name' in: ToolSessionEditFixture.
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result'.
	self assert: #('from' 'limit' 'methods' 'name' 'total') asArray equals: (self keysOf: result).
	self assert: { name. 4. 1. ToolSession methodListLimit } equals: { result at: 'name'. result at: 'total'. result at: 'from'. result at: 'limit' }.
	self assert: { name , ' instance refersInBlock'. name , ' instance refersInFrame'. name , ' class refersOnClassSide'. 'ToolSessionEditFixture instance ' , other }
		equals: (self addressesIn: result).
	rows := result at: 'methods'.
	self assert: (rows allSatisfy: [ :row | (self keysOf: row) = #('class' 'package' 'protocol' 'selector' 'side') asArray and: [ (row at: 'protocol') = 'checks' ] ]).
	self assert: { package. package. package. 'Web-Tools' } equals: (rows collect: [ :row | row at: 'package' ]) asArray.
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name. 'from'. 3. 'limit'. 1 })) at: 'result'.
	self assert: { 4. 3. 1. { name , ' class refersOnClassSide' } } equals: { result at: 'total'. result at: 'from'. result at: 'limit'. self addressesIn: result }.
	self ask: session op: 'code.removeMethod' args: (self args: { 'class'. name. 'side'. 'instance'. 'selector'. 'refersInFrame' }).
	self assert: 3 equals: (((self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result') at: 'total').
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.references' args: (self args: { 'name'. 'NoSuchClassAnywhere' }))) at: 'tag').
	{ #(). #('name' ''). { 'name'. name. 'from'. 0 }. { 'name'. name. 'limit'. 0 }. { 'name'. name. 'limit'. ToolSession methodListLimitMaximum + 1 } } do: [ :each |
		self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.references' args: (self args: each))) at: 'tag') ].
	self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { 0. 1. { 'ToolSessionEditFixture instance ' , other } } equals: { result at: 'total'. result at: 'retiredTotal'. ((result at: 'retired') collect: [ :row | (row at: 'class') , ' ' , (row at: 'side') , ' ' , (row at: 'selector') ]) asArray }.
	self removeSelector: other from: ToolSessionEditFixture.
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.references' args: (self args: { 'name'. name }))) at: 'tag') ]
		ensure: [
			self removeSelector: other from: ToolSessionEditFixture.
			(Smalltalk includesKey: name asSymbol) ifTrue: [ self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }) ].
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - menus' }
ToolSessionTest >> testAClassVariableByTheNameOfAClassIsNoReferenceToIt [
	"ADR-014, ADR-021 C.6: a class variable has a binding of its own. A method that reads one which bears the name of a class, and holds it, refers to no class of that name by it, neither the bound one nor a retired one; so for a plain variable, for one declared var and for an inherited one."
	| session package name |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'LyNamed') asString.
	self define: (self header: name keys: ', #superclass : #IdentityObject') in: package through: session.
	#( '' 'var ' ) do: [ :form |
		| holder below found result |
		holder := (self freshName: 'LyHolder') asString.
		below := (self freshName: 'LyHolderBelow') asString.
		self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: holder keys: ', #superclass : #IdentityObject, #classVars : [ ''' , form , name , ''' ]'. 'methods'. { self args: { 'side'. 'class'. 'source'. 'initialize ' , name , ' := Smalltalk at: #' , name } } }).
		self define: (self header: below keys: ', #superclass : #' , holder) in: package through: session.
		(Smalltalk at: holder asSymbol) addSelector: #held withMethod: (Compiler compile: 'held ^ ' , name in: (Smalltalk at: holder asSymbol) classified: #checks).
		(Smalltalk at: below asSymbol) addSelector: #heldBelow withMethod: (Compiler compile: 'heldBelow ^ ' , name in: (Smalltalk at: below asSymbol) classified: #checks).
		self assert: (Smalltalk at: name asSymbol) == (Smalltalk at: below asSymbol) new heldBelow.
		found := Behavior methodsHoldingBindingsNamed: name asSymbol.
		self assert: ({ holder. below } allSatisfy: [ :each | found includes: (Smalltalk at: each asSymbol) ]).
		result := (self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result'.
		self assert: { 0. #() asArray } equals: { result at: 'total'. result at: 'methods' }.
		self deny: ((result at: 'retiredTotal' ifAbsent: [ 0 ]) > 0).
		self ask: session op: 'code.removeClass' args: (self args: { 'name'. below }).
		self ask: session op: 'code.removeClass' args: (self args: { 'name'. holder }) ]
]

{ #category : #'tests - menus' }
ToolSessionTest >> testAnswersTheMethodsBoundToARetiredVersionApart [
	"Slice WS-K43 (ADR-021 C.5, C.6; section 28.6.2, 28.6.6; TESSERA's observation of 2026-11-25): a method compiled against a class that was removed keeps its binding, and its value, for its code — never rebound by itself. code.removeClass says how many methods keep the removed class (retiredReferences, and a warning); code.references of the name, no class bound to it, answers them under retired and none under methods; code.defineClass of the name again warns with their count and the fix; code.references of the new class answers them apart — retired, retiredTotal, retiredText, each row with retiredVersion { name, version, identityHash } of the removed class — and its own references under methods; a method saved again with its source refers to the bound class and moves to methods. A new version rebinds the name's binding in place (C.5): the methods compiled before it refer to the new version, under methods, and the retired list keeps only the removed class's."
	| session package name first var class var reply var result |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'K43Retired') asString.
	self define: (self header: name keys: ', #superclass : #IdentityObject') in: package through: session.
	first := Smalltalk at: name asSymbol.
	[ self install: 'k43Refers ^ ' , name in: ToolSessionEditFixture.
	self install: 'k43RefersInBlock ^ #(1) collect: [ :each | ' , name , ' ]' in: ToolSessionEditFixture class.
	reply := (self ask: session op: 'code.removeClass' args: (self args: { 'name'. name })) at: 'result'.
	self assert: 2 equals: (reply at: 'retiredReferences').
	self assert: ((reply at: 'warnings') anySatisfy: [ :each | (each beginsWith: '2 methods refer to a retired version of ' , name) and: [ each includesSubstring: 'no class is bound to ' , name ] ]).
	self assert: first == ToolSessionEditFixture new k43Refers.
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { name. 0. #() asArray. 2 } equals: { result at: 'name'. result at: 'total'. result at: 'methods'. result at: 'retiredTotal' }.
	self assert: { 'ToolSessionEditFixture instance k43Refers'. 'ToolSessionEditFixture class k43RefersInBlock' }
		equals: ((result at: 'retired') collect: [ :row | (row at: 'class') , ' ' , (row at: 'side') , ' ' , (row at: 'selector') ]) asArray.
	self assert: ((result at: 'retired') allSatisfy: [ :row | | version |
		version := row at: 'retiredVersion'.
		{ version at: 'name'. version at: 'version'. version at: 'identityHash' } = { name. 1. first identityHash } ]).
	reply := self define: (self header: name keys: ', #superclass : #IdentityObject') in: package through: session.
	self assert: ((reply at: 'warnings' ifAbsent: [ #() ]) anySatisfy: [ :each | (each beginsWith: '2 methods refer to a retired version of ' , name) and: [ each includesSubstring: 'save each again with its source' ] ]).
	class := Smalltalk at: name asSymbol.
	self deny: class == first.
	self assert: first == ToolSessionEditFixture new k43Refers.
	self install: 'k43RefersBound ^ ' , name in: ToolSessionEditFixture.
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { 1. 2 } equals: { result at: 'total'. result at: 'retiredTotal' }.
	self assert: { 'ToolSessionEditFixture instance k43RefersBound' } equals: (self addressesIn: result).
	self assert: ((result at: 'retiredText') includesSubstring: 'save each again with its source').
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name. 'limit'. 1 })) at: 'result'.
	self assert: { 1. 2 } equals: { (result at: 'retired') size. result at: 'retiredTotal' }.
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. (ToolSessionEditFixture >> #k43Refers) sourceCode. 'category'. 'checks' }).
	self assert: (reply includesKey: 'result') description: (Json render: reply).
	self assert: class == ToolSessionEditFixture new k43Refers.
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { 2. 1 } equals: { result at: 'total'. result at: 'retiredTotal' }.
	self assert: { 'ToolSessionEditFixture instance k43Refers'. 'ToolSessionEditFixture instance k43RefersBound' } equals: (self addressesIn: result).
	reply := (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''a'' ]'. 'newVersion'. true })) at: 'result'.
	self assert: 'classVersioned' equals: (reply at: 'change').
	self deny: (Smalltalk at: name asSymbol) == class.
	self assert: (Smalltalk at: name asSymbol) == ToolSessionEditFixture new k43Refers.
	self assert: (Smalltalk at: name asSymbol) == ToolSessionEditFixture new k43RefersBound.
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. name })) at: 'result'.
	self assert: { 2. 1. first identityHash } equals: { result at: 'total'. result at: 'retiredTotal'. ((result at: 'retired') first at: 'retiredVersion') at: 'identityHash' } ]
		ensure: [
			#(#k43Refers #k43RefersBound) do: [ :each | self removeSelector: each from: ToolSessionEditFixture ].
			self removeSelector: #k43RefersInBlock from: ToolSessionEditFixture class.
			(Smalltalk includesKey: name asSymbol) ifTrue: [ self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }) ].
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - menus' }
ToolSessionTest >> testAnAbandonedDefinitionIsNeverAnsweredByTheReferencesWalk [
	"The re-check of slice WS-K43 (its n5; ADR-021 C.3, C.8): a definition whose class-side initialize stores an identity object is abandoned — refused with BoundaryViolation's sentence, its class left in the class table unbound and unlinked, Smalltalk classNamed: nil —, and its method that names ToolSessionEditFixture is answered neither by Behavior methodsHoldingBindingsNamed: nor by code.references, so that no tool hands that class to an evaluation to instantiate. The reviewer's probe, made a test."
	| session package name var refusal var found var result |
	session := ToolSession on: connection.
	package := self freshName: 'K43AbPkg'.
	name := self freshName: 'K43Abandoned'.
	PackageManager apply: (PackageDefinition name: package requires: #() comment: 'A scratch package of ToolSessionTest.').
	[ refusal := PackageManager
		apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #classVars : [ ''Table'' ], #category : ''' , package , ''' }' comment: nil newVersion: false methods: { { #class. 'initialize Table := OrderedCollection new'. #init }. { #instance. 'k43Probe ^ ToolSessionEditFixture'. #x } })
		ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: (refusal text includesSubstring: 'shareable').
	self deny: (Smalltalk includesKey: name).
	self assert: (Smalltalk classNamed: name) isNil.
	found := Behavior methodsHoldingBindingsNamed: #ToolSessionEditFixture.
	self assert: ((1 to: found size by: 3) select: [ :index | (Behavior nameOf: (Behavior instanceSideOf: (found at: index))) == name ]) isEmpty.
	self deny: ((1 to: found size by: 3) select: [ :index | (found at: index + 1) == #k43Probe ]) notEmpty.
	result := (self ask: session op: 'code.references' args: (self args: { 'name'. 'ToolSessionEditFixture'. 'limit'. ToolSession methodListLimitMaximum })) at: 'result'.
	self assert: (((result at: 'methods') , (result at: 'retired' ifAbsent: [ #() ])) select: [ :row | (row at: 'class') = name asString ]) isEmpty ]
		ensure: [ PackageManager apply: (PackageRemoval name: package) ifRefused: [ :each | nil ] ]
]

{ #category : #'tests - menus' }
ToolSessionTest >> testRemovesAProtocolWithItsMethodsOrNothing [
	"code.removeProtocol { class, side, protocol, selectors? } (slice WS-E10.1): under --sources-dir — a SourcesWriter over RecordingFiles — every method filed under the protocol removed through the code.removeMethod path, the reply { protocol, removed, epoch, written, warnings } naming the class's file once and the file the class's own again; the other protocols kept. Refused before any removal, every method kept: stale { selectors } when the confirmed methods are not the protocol's; refused for the class side's protocol that holds the generated initializeDeclaredBindings (properties initializeDeclaredBindings) and for a retired version (retired); inside a transaction (TransactionEffectError); notFound for a protocol without a method; badRequest for a missing protocol or mistyped selectors."
	| files path session doomed var result var refusal initialization package name replies |
	files := RecordingFiles new.
	path := '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	files at: path put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	doomed := #(#toolDoomedOne #toolDoomedTwo #toolDoomedThree).
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	[ doomed do: [ :each |
		self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. each asString , ' ^ 1'. 'category'. 'toolDoomed' }) ].
	self assert: ((files textAt: path) includesSubstring: 'toolDoomedTwo').
	result := self errorOf: (self ask: session op: 'code.removeProtocol' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'protocol'. 'toolDoomed'. 'selectors'. #('toolDoomedOne' 'toolDoomedTwo') })).
	self assert: { 'stale'. #('toolDoomedOne' 'toolDoomedThree' 'toolDoomedTwo') asArray } equals: { result at: 'tag'. result at: 'selectors' }.
	self assert: (doomed allSatisfy: [ :each | ToolSessionEditFixture includesSelector: each ]).
	connection queue: (Json render: (Dictionary new at: 'id' put: 1; at: 'op' put: 'code.removeProtocol'; at: 'args' put: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'protocol'. 'toolDoomed' }); yourself)).
	Transaction atomic: [ session step ].
	refusal := self errorOf: connection sentObjects last.
	self assert: { 'refused'. 'TransactionEffectError' } equals: { refusal at: 'tag'. refusal at: 'reason' }.
	self assert: (doomed allSatisfy: [ :each | ToolSessionEditFixture includesSelector: each ]).
	result := (self ask: session op: 'code.removeProtocol' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'protocol'. 'toolDoomed'. 'selectors'. #('toolDoomedTwo' 'toolDoomedOne' 'toolDoomedThree') })) at: 'result'.
	self assert: #('epoch' 'protocol' 'removed' 'warnings' 'written') asArray equals: (self keysOf: result).
	self assert: { 'toolDoomed'. #('toolDoomedOne' 'toolDoomedThree' 'toolDoomedTwo') asArray. #('Web-Tools/ToolSessionEditFixture.class.st') asArray. #() asArray }
		equals: { result at: 'protocol'. result at: 'removed'. result at: 'written'. result at: 'warnings' }.
	self assert: (result at: 'epoch') isInteger.
	self deny: (doomed anySatisfy: [ :each | ToolSessionEditFixture includesSelector: each ]).
	self assert: (ToolSessionEditFixture includesSelector: #original).
	self assert: (files textAt: path) equals: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'code.removeProtocol' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'protocol'. 'toolDoomed' }))) at: 'tag') ]
		ensure: [ doomed do: [ :each | self removeSelector: each from: ToolSessionEditFixture ] ].
	initialization := ClassSideFormsFixture class selectorsInProtocol: 'class initialization'.
	refusal := self errorOf: (self ask: session op: 'code.removeProtocol' args: (self args: { 'class'. 'ClassSideFormsFixture'. 'side'. 'class'. 'protocol'. 'class initialization' })).
	self assert: { 'refused'. #('initializeDeclaredBindings') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	self assert: initialization equals: (ClassSideFormsFixture class selectorsInProtocol: 'class initialization').
	package := self scratchPackageIn: session.
	name := (self freshName: 'E101Protocols') asString.
	self define: (self header: name keys: ', #superclass : #IdentityObject') in: package through: session.
	self install: 'kept ^ 1' in: (Smalltalk at: name asSymbol).
	self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	refusal := self errorOf: (self ask: session op: 'code.removeProtocol' args: (self args: { 'class'. name. 'side'. 'instance'. 'protocol'. 'checks' })).
	self assert: { 'refused'. #('retired') asArray } equals: { refusal at: 'tag'. refusal at: 'properties' }.
	self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }).
	replies := { #('class' 'ToolSessionEditFixture' 'side' 'instance').
		#('class' 'ToolSessionEditFixture' 'side' 'instance' 'protocol' '').
		#('class' 'ToolSessionEditFixture' 'side' 'instance' 'protocol' 'fixture' 'selectors' 'original') } collect: [ :each |
			self errorOf: (self ask: session op: 'code.removeProtocol' args: (self args: each)) ].
	self assert: #('badRequest' 'badRequest' 'badRequest') asArray equals: (replies collect: [ :each | each at: 'tag' ]) asArray.
	self assert: (ToolSessionEditFixture includesSelector: #original)
]

{ #category : #'tests - menus' }
ToolSessionTest >> testListsTheSuperclassPackageOfEachClass [
	"code.classes' entries carry superclassPackage since slice WS-E10.1 — the package the browser lists the superclass under, what the classes pane's hierarchy shows greyed for a superclass of another package —, beside the keys an older page reads."
	| result integer number |
	result := (self replyTo: '{"id": 1, "op": "code.classes", "args": {"package": "Kernel-Numbers"}}') at: 'result'.
	integer := self entryNamed: 'Integer' in: result.
	self assert: #('category' 'kind' 'name' 'retired' 'superclass' 'superclassPackage' 'version') asArray equals: (self keysOf: integer).
	self assert: { 'Number'. 'Kernel-Numbers' } equals: { integer at: 'superclass'. integer at: 'superclassPackage' }.
	number := self entryNamed: 'Number' in: result.
	self assert: { 'Magnitude'. 'Kernel-Values' } equals: { number at: 'superclass'. number at: 'superclassPackage' }
]

{ #category : #'tests - system' }
ToolSessionTest >> testAnswersTheLocalSpaceInTheSystemDiagnostics [
	"diag.system's localSpace (ADR-037; the administrator's decision D193 (6); slice WS-Y4, the System view's group B; section 31): without manytalk --low-latency { on } alone, false, and diag.processes' rows carry localWords and localFreezes null — nothing of the local space is counted. With it the record has its fifty elements and the reply its ten groups: what is in force as RuntimeDiagnostics localSpace answers it (the live bound four budgets), the freezes by cause with the footprint bound's among them, the share of the words allocated locally between 0 and 1, the collections, escapes, the space now, the global stops, the Freeze rows that froze the most as { row, freezes } and the checks — counts only —; and every process row's localWords and localFreezes are Integers."
	| raw result local rows |
	RuntimeDiagnostics collectLocalGarbage.
	raw := RuntimeDiagnostics localSpace.
	result := (self replyTo: '{"id": 1, "op": "diag.system", "args": {}}') at: 'result'.
	local := result at: 'localSpace'.
	rows := ((self replyTo: '{"id": 2, "op": "diag.processes", "args": {}}') at: 'result') at: 'processes'.
	self deny: rows isEmpty.
	(raw at: 1) == true ifFalse: [
		self assert: #('on') asArray equals: (self keysOf: local).
		self assert: (local at: 'on') == false.
		rows do: [ :row |
			self assert: (row at: 'localWords') isNil.
			self assert: (row at: 'localFreezes') isNil ].
		^ self ].
	self assert: 50 equals: raw size.
	self assert: (local at: 'on') == true.
	self assert: #('checks' 'collections' 'escapes' 'freezes' 'inForce' 'now' 'on' 'stops' 'topRows' 'words') asArray equals: (self keysOf: local).
	self assert: #('budgetWords' 'footprintBoundWords' 'liveBoundWords' 'sizeCutWords') asArray equals: (self keysOf: (local at: 'inForce')).
	self assert: (raw at: 2) equals: ((local at: 'inForce') at: 'budgetWords').
	self assert: (raw at: 2) * 4 equals: ((local at: 'inForce') at: 'liveBoundWords').
	self assert: (raw at: 38) equals: ((local at: 'inForce') at: 'sizeCutWords').
	self assert: #('attempt' 'bound' 'footprint' 'frozenWords' 'native' 'overflow' 'primitive' 'reflection') asArray equals: (self keysOf: (local at: 'freezes')).
	self assert: ((local at: 'freezes') at: 'footprint') >= (raw at: 15).
	self assert: #('global' 'globalWords' 'localObjects' 'localShare' 'localWords') asArray equals: (self keysOf: (local at: 'words')).
	self assert: #('attempt' 'blocked' 'class' 'detached' 'execution' 'format' 'full' 'size' 'tag') asArray equals: (self keysOf: ((local at: 'words') at: 'global')).
	self assert: (((local at: 'words') at: 'localShare') isNil or: [ ((local at: 'words') at: 'localShare') between: 0 and: 1 ]).
	self assert: #('count' 'framesRead' 'longestMillis' 'markedWords' 'overOneMs' 'totalMillis') asArray equals: (self keysOf: (local at: 'collections')).
	self assert: ((local at: 'collections') at: 'count') >= (raw at: 5).
	self assert: #('crossings' 'escapedObjects' 'escapedWords' 'largestWalk' 'walks') asArray equals: (self keysOf: (local at: 'escapes')).
	self assert: #('carvedWords' 'domains' 'frozenPendingWords' 'poolWords') asArray equals: (self keysOf: (local at: 'now')).
	self assert: ((local at: 'now') at: 'domains') >= 1.
	self assert: #('chunkWords' 'copiedWords' 'spaceFull' 'stops') asArray equals: (self keysOf: (local at: 'stops')).
	(local at: 'topRows') do: [ :each |
		self assert: #('freezes' 'row') asArray equals: (self keysOf: each).
		self assert: (each at: 'row') isString.
		self assert: (each at: 'freezes') >= 1 ].
	self assert: #('foreign' 'violations') asArray equals: (self keysOf: (local at: 'checks')).
	rows do: [ :row |
		self assert: (row at: 'localWords') isInteger.
		self assert: (row at: 'localFreezes') isInteger ]
]

{ #category : #'tests - system' }
ToolSessionTest >> testAnswersTheSystemDiagnosticsInOneReply [
	"diag.system (slice WS-E10.2, the System reporter; section 31, 29.1): one reply with every section — the options the session runs with (the executor and workers as diag.workers counts them, the seed, Level 0's mode, the speculation window, the ledger's capacities, the mailbox capacity, the ceiling or the fixed heap, the copy threads in force, the knee, the placement, the compaction setting in force, the method cache), the heap now with the pauses' share of the session's wall time, the collections', compactions' and copy threads' records under their names (the count-up's steps as records), the ledger's fifteen counts, the actors' and the weak references' counts, Level 0's record under a Level 0 form and null otherwise, and the two tunables."
	| result options heap tunables workers |
	RuntimeDiagnostics collectGarbage.
	result := (self replyTo: '{"id": 1, "op": "diag.system", "args": {}}') at: 'result'.
	self assert: #('actors' 'collections' 'compactions' 'copyThreads' 'heap' 'idleTrigger' 'jit' 'ledger' 'levelZero' 'localSpace' 'options' 'pauses' 'transactions' 'triggers' 'tunables' 'weakReferences' 'wordBytes') asArray equals: (self keysOf: result).
	self assert: 8 equals: (result at: 'wordBytes').
	options := result at: 'options'.
	self assert: #('breakEvenWords' 'ceilingWords' 'compaction' 'copyThreads' 'countedUp' 'executor' 'fixedWords' 'knee' 'ledgerCapacities' 'levelZero' 'mailboxCapacity' 'methodCache' 'placement' 'pools' 'secondaryPool' 'seed' 'speculationWindow' 'workers') asArray equals: (self keysOf: options).
	workers := RuntimeDiagnostics workers.
	self assert: (workers at: 1) asString equals: (options at: 'executor').
	self assert: (workers at: 2) equals: (options at: 'workers').
	self assert: RuntimeDiagnostics seed equals: (options at: 'seed').
	self assert: RuntimeDiagnostics levelZeroMode asString equals: (options at: 'levelZero').
	self assert: RuntimeDiagnostics speculationWindow equals: (options at: 'speculationWindow').
	self assert: Actor defaultMailboxCapacity equals: (options at: 'mailboxCapacity').
	self assert: #('actors' 'aggregates' 'children' 'endpoints' 'leases') asArray equals: (self keysOf: (options at: 'ledgerCapacities')).
	self assert: (RuntimeDiagnostics actorCounts at: 3) equals: ((options at: 'ledgerCapacities') at: 'actors').
	self assert: ((options at: 'ceilingWords') isNil or: [ (options at: 'fixedWords') isNil ]).
	self assert: (RuntimeDiagnostics heap at: 8) equals: (options at: 'copyThreads').
	self assert: (RuntimeDiagnostics copyThreads at: 1) equals: (options at: 'knee').
	self assert: (#('compact' 'spread' 'none') includes: (options at: 'placement')).
	self assert: (RuntimeDiagnostics compactions at: 8) asString equals: (options at: 'compaction').
	self assert: #('fixed' 'methods' 'sets') asArray equals: (self keysOf: (options at: 'methodCache')).
	self assert: (RuntimeDiagnostics methodCache at: 3) equals: ((options at: 'methodCache') at: 'methods').
	heap := result at: 'heap'.
	self assert: #('carvedWords' 'collections' 'compactionLastMillis' 'compactionMaxMillis' 'compactions' 'elapsedMillis' 'lastMillis' 'liveWords' 'lowSpace' 'lowSpaceCriticals' 'lowSpaceEpisodes' 'lowestRoomWords' 'maxMillis' 'pauseShare' 'sideTableWords' 'switched' 'switches' 'thresholdWords' 'totalMillis' 'touchedWords') asArray equals: (self keysOf: heap).
	self assert: (RuntimeDiagnostics lowSpace at: 1) asString equals: (heap at: 'lowSpace').
	self assert: (heap at: 'collections') >= 1.
	self assert: (heap at: 'liveWords') > 0.
	self assert: (heap at: 'touchedWords') >= (heap at: 'carvedWords').
	self assert: (heap at: 'maxMillis') <= (heap at: 'totalMillis').
	self assert: (heap at: 'elapsedMillis') > 0.
	self assert: ((heap at: 'pauseShare') between: 0 and: 1).
	self assert: ((heap at: 'switched') == true or: [ (heap at: 'switched') == false ]).
	self assert: ToolSession collectionFieldNames sorted asArray equals: (self keysOf: (result at: 'collections')).
	self assert: 10 equals: (result at: 'compactions') size.
	self assert: 12 equals: (result at: 'copyThreads') size.
	((result at: 'copyThreads') at: 'steps') do: [ :step | self assert: #('nanos' 'threads' 'words') asArray equals: (self keysOf: step) ].
	self assert: 17 equals: (result at: 'ledger') size.
	self assert: #('capacity' 'existing' 'reclaimed') asArray equals: (self keysOf: (result at: 'actors')).
	self assert: #('actorsCollected' 'cleared' 'ephemeronsCleared' 'symbolsDropped') asArray equals: (self keysOf: (result at: 'weakReferences')).
	RuntimeDiagnostics levelZeroMode = #disabled
		ifTrue: [ self assert: (result at: 'levelZero') isNil ]
		ifFalse: [ self assert: RuntimeDiagnostics levelZeroMode asString equals: ((result at: 'levelZero') at: 'mode') ].
	tunables := result at: 'tunables'.
	self assert: #('copyThreads' 'compaction') asArray equals: (tunables collect: [ :each | each at: 'name' ]) asArray.
	self assert: #('kind' 'max' 'min' 'name' 'option' 'reason' 'settable' 'value') asArray equals: (self keysOf: tunables first).
	self assert: (RuntimeDiagnostics heap at: 11) equals: (tunables first at: 'max').
	self assert: (options at: 'copyThreads') equals: (tunables first at: 'value').
	self assert: #('auto' 'always' 'never') asArray equals: ((tunables at: 2) at: 'choices') asArray.
	self assert: (options at: 'compaction') equals: ((tunables at: 2) at: 'value').
	((workers at: 1) = #reference and: [ RuntimeDiagnostics levelZeroMode ~= #disabled ])
		ifTrue: [
			self assert: false equals: (tunables first at: 'settable').
			self assert: ((tunables first at: 'reason') includesSubstring: 'seed') ]
]

{ #category : #'tests - system' }
ToolSessionTest >> testAnswersThePressureCountersInTheSystemDiagnostics [
	"diag.system's pressure counters (slice WS-E11; the counters' plan's groups A, C and D; section 31, 29.1): triggers, the collections by what asked for them — threshold, requested, idle, save, backstop, localSpaceFull, layoutChange —, and pauses, by their pause — below 1 ms, 1 to 10, 10 to 50, 50 to 100, 100 ms and more, and the hiccups of 50 ms and more —, each summing to the collections of the same reading, a collection requested here counted under requested; idleTrigger, RuntimeDiagnostics idleTrigger under its thirteen names; transactions, the session's totals under their eight, a transaction committed here counted; jit, the JIT's reading under its eleven, its exits each { cause, count } where MANYTALK_JIT_STATS merges them and null otherwise. Counts only: every value a number, a Boolean, a setting's name or null."
	| first result triggers pauses idle transactions jit sum |
	first := (self replyTo: '{"id": 1, "op": "diag.system", "args": {}}') at: 'result'.
	RuntimeDiagnostics collectGarbage.
	Transaction atomic: [ 3 + 4 ].
	result := (self replyTo: '{"id": 2, "op": "diag.system", "args": {}}') at: 'result'.
	triggers := result at: 'triggers'.
	self assert: #('backstop' 'idle' 'layoutChange' 'localSpaceFull' 'requested' 'save' 'threshold') asArray equals: (self keysOf: triggers).
	sum := [ :record | record values inject: 0 into: [ :total :each | total + each ] ].
	self assert: ((result at: 'collections') at: 'count') equals: (sum value: triggers).
	self assert: (triggers at: 'requested') >= (((first at: 'triggers') at: 'requested') + 1).
	pauses := result at: 'pauses'.
	self assert: #('below1Ms' 'from100Ms' 'from10To50Ms' 'from1To10Ms' 'from50To100Ms' 'hiccups') asArray equals: (self keysOf: pauses).
	self assert: (pauses at: 'hiccups') equals: (pauses at: 'from50To100Ms') + (pauses at: 'from100Ms').
	self assert: ((result at: 'collections') at: 'count') equals: (sum value: pauses) - (pauses at: 'hiccups').
	idle := result at: 'idleTrigger'.
	self assert: ToolSession idleTriggerFieldNames sorted asArray equals: (self keysOf: idle).
	self assert: ((idle at: 'on') == true or: [ (idle at: 'on') == false ]).
	(idle at: 'on') ifFalse: [ self assert: 0 equals: (idle at: 'collections') ].
	transactions := result at: 'transactions'.
	self assert: ToolSession transactionFieldNames sorted asArray equals: (self keysOf: transactions).
	self assert: (transactions at: 'commits') >= (((first at: 'transactions') at: 'commits') + 1).
	self assert: (transactions at: 'aborts') equals: (transactions at: 'abortsByException') + (transactions at: 'abortsByCancellation') + (transactions at: 'abortsByExhaustion').
	jit := result at: 'jit'.
	self assert: ToolSession jitFieldNames sorted asArray equals: (self keysOf: jit).
	self assert: (#('off' 'on' 'stress') includes: (jit at: 'setting')).
	(jit at: 'exits') isNil ifFalse: [
		(jit at: 'exits') do: [ :each |
			self assert: #('cause' 'count') asArray equals: (self keysOf: each).
			self assert: (each at: 'cause') isString.
			self assert: (each at: 'count') >= 0 ] ].
	(Array with: triggers with: pauses with: idle with: transactions) do: [ :record |
		record valuesDo: [ :each | self assert: (each isNil or: [ each isNumber or: [ each == true or: [ each == false ] ] ]) ] ]
]

{ #category : #'tests - system' }
ToolSessionTest >> testCollectsGarbageOnRequestWithThePauseAndTheHeapBeforeAndAfter [
	"system.collectGarbage (slice WS-E10.2; ADR-034 B.4): a requested collection answers the collections so far, more than before, the pause it took in milliseconds and the heap's words before and after it; compacting true compacts under every setting but never, where it copies (compacted false); compacting that is not a Boolean is a badRequest, nothing collected. A collection nobody requested may fall inside any request — under MANYTALK_GC_STRESS=N one at every Nth allocation, wherever it falls —, so the counts are compared as more than before, and the refusal's over up to five refusals in a row, one of which must leave the count as it was (slice WS-K36): a refusal that collected moves it every time, while a stress collection falls N allocations after the last one, and a refusal's round trip with its two readings allocates about 200 objects — at check.sh's N of 10 000 or the release gate's 2 000 at most every other refusal is crossed."
	| before reply compacting |
	before := RuntimeDiagnostics collections at: 1.
	reply := (self replyTo: '{"id": 1, "op": "system.collectGarbage", "args": {}}') at: 'result'.
	self assert: #('after' 'before' 'collections' 'compacted' 'compacting' 'pauseMillis') asArray equals: (self keysOf: reply).
	self assert: false equals: (reply at: 'compacting').
	self assert: (reply at: 'collections') > before.
	self assert: (reply at: 'pauseMillis') isFloat.
	self assert: #('carvedWords' 'liveWords' 'sideTableWords' 'thresholdWords' 'touchedWords') asArray equals: (self keysOf: (reply at: 'before')).
	self assert: ((reply at: 'after') at: 'liveWords') > 0.
	self assert: ((reply at: 'after') at: 'touchedWords') >= ((reply at: 'after') at: 'carvedWords').
	compacting := (self replyTo: '{"id": 2, "op": "system.collectGarbage", "args": {"compacting": true}}') at: 'result'.
	self assert: true equals: (compacting at: 'compacting').
	self assert: (compacting at: 'collections') > (reply at: 'collections').
	self assert: (RuntimeDiagnostics compactions at: 8) ~= #never equals: (compacting at: 'compacted').
	self assert: ((1 to: 5) anySatisfy: [ :each |
		| count refusal |
		count := RuntimeDiagnostics collections at: 1.
		refusal := self replyTo: '{"id": 3, "op": "system.collectGarbage", "args": {"compacting": "yes"}}'.
		self assert: 'badRequest' equals: ((refusal at: 'error') at: 'tag').
		count = (RuntimeDiagnostics collections at: 1) ])
		description: 'each of five refused requests in a row moved the collection count'
]

{ #category : #'tests - system' }
ToolSessionTest >> testSetsTheCollectorSettingsAtRunTimeAndRefusesBeforeAnyChange [
	"system.set (slice WS-E10.2; ADR-032 B, D.4 and ADR-034 B.1 as amended): the copy threads set to two answer { name, value, previous }, the count in force two, unless the reference executor runs a Level 0 form, where the runtime refuses (refused, InvalidArgument, naming the seed) and the count stays; the compaction setting set to always answers the setting it replaced and always in force; each is set back. Another name, a count out of range or of the wrong type and another word are badRequests; nothing changes."
	| start inForce reply setting |
	#('{"id": 1, "op": "system.set", "args": {"name": "workers", "value": 2}}'
	  '{"id": 2, "op": "system.set", "args": {"name": "copyThreads", "value": 0}}'
	  '{"id": 3, "op": "system.set", "args": {"name": "copyThreads", "value": "two"}}'
	  '{"id": 4, "op": "system.set", "args": {"name": "copyThreads", "value": 4097}}'
	  '{"id": 5, "op": "system.set", "args": {"name": "compaction", "value": "sometimes"}}'
	  '{"id": 6, "op": "system.set", "args": {}}') do: [ :request |
		self assert: 'badRequest' equals: (((self replyTo: request) at: 'error') at: 'tag') ].
	start := RuntimeDiagnostics copyThreads at: 1.
	inForce := RuntimeDiagnostics heap at: 8.
	reply := self replyTo: '{"id": 7, "op": "system.set", "args": {"name": "copyThreads", "value": 2}}'.
	((RuntimeDiagnostics workers at: 1) = #reference and: [ RuntimeDiagnostics levelZeroMode ~= #disabled ])
		ifTrue: [
			self assert: 'refused' equals: ((reply at: 'error') at: 'tag').
			self assert: 'InvalidArgument' equals: ((reply at: 'error') at: 'reason').
			self assert: (((reply at: 'error') at: 'text') includesSubstring: 'seed').
			self assert: inForce equals: (RuntimeDiagnostics heap at: 8) ]
		ifFalse: [
			(inForce > 0 and: [ (RuntimeDiagnostics heap at: 11) >= 2 or: [ start = 2 ] ]) ifTrue: [
				[	self assert: 'copyThreads' equals: ((reply at: 'result') at: 'name').
					self assert: 2 equals: ((reply at: 'result') at: 'value').
					self assert: inForce equals: ((reply at: 'result') at: 'previous').
					self assert: 2 equals: (RuntimeDiagnostics heap at: 8) ]
						ensure: [ RuntimeDiagnostics copyThreads: start ] ] ].
	setting := (RuntimeDiagnostics compactions at: 8) asString.
	setting = 'never' ifFalse: [
		[	| answer |
			answer := (self replyTo: '{"id": 8, "op": "system.set", "args": {"name": "compaction", "value": "always"}}') at: 'result'.
			self assert: 'compaction' equals: (answer at: 'name').
			self assert: 'always' equals: (answer at: 'value').
			self assert: setting equals: (answer at: 'previous').
			self assert: #always equals: (RuntimeDiagnostics compactions at: 8) ]
				ensure: [ RuntimeDiagnostics compactionSetting: setting asSymbol ] ].
	self assert: setting equals: (RuntimeDiagnostics compactions at: 8) asString
]

{ #category : #'tests - mcp workspaces' }
ToolSessionTest >> testAnIntegerOfVeryManyDigitsIsToldByTheirNumber [
	"By eval.evaluate and in the inspector's fields; one digit fewer than the limit allows, and it is printed."
	| replies text fields |
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "1 bitShift: 4000000"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "(10 raisedTo: 100010) negated"}}'.
	connection queue: '{"id": 3, "op": "eval.evaluate", "args": {"source": "(10 raisedTo: 99990) negated"}}'.
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "{ 2 raisedTo: 333000. 7 }", "printLimit": 10}}'.
	connection queue: '{"id": 5, "op": "inspect.elements", "args": {"ref": 4}}'.
	replies := self runSession.
	text := [ :index | ((replies at: index) at: 'result') at: 'printString' ].
	self assert: 'an Integer of about 1,204,120 digits' equals: (text value: 1).
	self assert: 'LargeInteger' equals: (((replies at: 1) at: 'result') at: 'className').
	self assert: 'a negative Integer of about 100,010 digits' equals: (text value: 2).
	self assert: 99992 equals: (text value: 3) size.
	self assert: ((text value: 3) beginsWith: '-1000').
	self assert: 4 equals: (((replies at: 4) at: 'result') at: 'object').
	fields := ((replies at: 5) at: 'result') at: 'elements'.
	self assert: 'an Integer of about 100,243 digits' equals: ((fields at: 1) at: 'printString').
	self assert: '7' equals: ((fields at: 2) at: 'printString')
]

{ #category : #'tests - mcp workspaces' }
ToolSessionTest >> testEvaluateTakesArgumentsAndCutsThePrintString [
	"eval.evaluate's optional arguments and printLimit (slice WS-MC1a; ADR-035 E.2, E.6): handles of the session's inspected objects become the arguments of the block the source answers; an unknown handle is notFound, arguments that are no Array of Integers a badRequest, a source that answers no block of that many arguments a failed evaluation; printLimit cuts the print string with a mark saying how much was cut and adds printStringSize."
	| replies cut |
	connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "Array new: 3"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "[ :each | each size + 1 ]", "arguments": [1]}}'.
	connection queue: '{"id": 3, "op": "eval.evaluate", "args": {"source": "[ :each | each size ]", "arguments": [77]}}'.
	connection queue: '{"id": 4, "op": "eval.evaluate", "args": {"source": "3", "arguments": "one"}}'.
	connection queue: '{"id": 5, "op": "eval.evaluate", "args": {"source": "''abcdefghij''", "printLimit": 5}}'.
	connection queue: '{"id": 6, "op": "eval.evaluate", "args": {"source": "3 + 4", "arguments": [1]}}'.
	replies := self runSession.
	self assert: 1 equals: (((replies at: 1) at: 'result') at: 'object').
	self assert: '4' equals: (((replies at: 2) at: 'result') at: 'printString').
	self assert: 'notFound' equals: (((replies at: 3) at: 'error') at: 'tag').
	self assert: 'badRequest' equals: (((replies at: 4) at: 'error') at: 'tag').
	cut := (replies at: 5) at: 'result'.
	self assert: 12 equals: (cut at: 'printStringSize').
	self assert: ((cut at: 'printString') beginsWith: '''abcd').
	self assert: ((cut at: 'printString') includesSubstring: '7 more characters cut').
	self assert: 'evaluationFailed' equals: (((replies at: 6) at: 'error') at: 'tag')
]

{ #category : #'tests - mcp workspaces' }
ToolSessionTest >> testEveryEvaluationPassesTheJournalsSeam [
	"The change journal's one seam in the session (ADR-035 J.3, J.9; slice WS-MC1a): every evaluation records its source, its outcome and its print string or failure text with the session's origin — an MCP workspace's handle (beWorkspace:named:, role mcp) —, and the change records its evaluation makes carry that origin and name the installed method, unmanaged (the direct path)."
	| journal records var session var entries var changes |
	journal := SharedQueue new: 16 producers: #many consumers: #one.
	records := SharedQueue new: 16.
	SystemChangeNotifier flush.
	SystemChangeNotifier subscribe: records reference.
	ChangeJournal install: journal reference.
	[ connection queue: '{"id": 1, "op": "eval.evaluate", "args": {"source": "3 + 4"}}'.
	connection queue: '{"id": 2, "op": "eval.evaluate", "args": {"source": "1 / 0"}}'.
	connection queue: '{"id": 3, "op": "eval.evaluate", "args": {"source": "ToolSessionEditFixture addSelector: #toolJournalSeam withMethod: (Compiler compile: ''toolJournalSeam ^ 1'' in: ToolSessionEditFixture classified: nil). 5"}}'.
	session := ToolSession on: connection.
	session beWorkspace: 'wtoolsessiontest' named: 'probe'.
	session run.
	SystemChangeNotifier flush ]
		ensure: [
			ChangeJournal install: recorder.
			SystemChangeNotifier unsubscribe: records reference.
			self removeSelector: #toolJournalSeam from: ToolSessionEditFixture ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	changes := OrderedCollection new.
	[ records isEmpty ] whileFalse: [ changes add: records next ].
	self assert: #mcp equals: session role.
	self assert: #(#succeeded #failed #succeeded) asArray equals: (entries collect: [ :each | each outcome ]) asArray.
	self assert: '5' equals: (entries at: 3) printed.
	self assert: (entries allSatisfy: [ :each | each kind == #evaluation and: [ each workspace = 'wtoolsessiontest' ] ]).
	self assert: '7' equals: entries first printed.
	self assert: ((entries at: 2) printed includesSubstring: 'zero') description: (entries at: 2) printed.
	self assert: 0 equals: entries first handles.
	self assert: (changes anySatisfy: [ :each |
		each selector == #toolJournalSeam and: [ each origin = 'wtoolsessiontest' and: [ each isThroughTools not and: [ each method notNil ] ] ] ]) description: changes printString
]

{ #category : #'tests - mcp workspaces' }
ToolSessionTest >> testACodeChangeAndItsFilesAreTwoEntriesOfTheSeam [
	"Under a sources writer (ADR-035 J.3, J.9; the integrator's ruling within D122): a save is PackageManager's #codeChange entry, recorded in its turn with the session's origin, its sequence number and files #follow, and the session's #filesWritten entry of the same sequence number naming the files the writer wrote; a removal the same; without a writer the manager's entry says no files follow, and none does."
	| files path journal var session var entries var plain |
	files := RecordingFiles new.
	path := '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	files at: path put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	journal := SharedQueue new: 32 producers: #many consumers: #one.
	ChangeJournal install: journal reference.
	[ session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files); origin: 'wpaired'.
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolJournalPaired ^ 1' category: 'checks' epoch: nil).
	connection queue: '{"id": 2, "op": "code.removeMethod", "args": {"class": "ToolSessionEditFixture", "side": "instance", "selector": "toolJournalPaired"}}'.
	session step; step.
	connection := RecordingConnection new.
	plain := ToolSession on: connection.
	connection queue: (self saveRequest: 3 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolJournalPaired ^ 2' category: 'checks' epoch: nil).
	plain step ]
		ensure: [
			ChangeJournal install: recorder.
			self removeSelector: #toolJournalPaired from: ToolSessionEditFixture ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	self assert: #(#codeChange #filesWritten #codeChange #filesWritten #codeChange) asArray equals: (entries collect: [ :each | each kind ]) asArray.
	self assert: (entries at: 1) sequence equals: (entries at: 2) sequence.
	self assert: (entries at: 3) sequence equals: (entries at: 4) sequence.
	self assert: (entries at: 1) sequence < (entries at: 3) sequence.
	self assert: ((entries copyFrom: 1 to: 4) allSatisfy: [ :each | each workspace = 'wpaired' ]).
	self assert: (entries at: 1) filesFollow.
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (entries at: 2) files.
	self assert: #absent equals: (entries at: 1) prior.
	self assert: 'toolJournalPaired ^ 1' equals: (entries at: 3) prior.
	self deny: (entries at: 5) filesFollow.
	self assert: #() asArray equals: ((ChangeJournal attributionIn: entries) at: 'unattributed')
]

{ #category : #'tests - test runs' }
ToolSessionTest >> testATestRunNamesTheChildThatFailed [
	"test.run: a failed assertion in a fork is a failure, with its text and the child it arose in (D245)."
	| var reply rows |
	(Smalltalk at: #TestRunnerFixture) arm.
	[ connection queue: '{"id": 1, "op": "test.run", "args": {"class": "FailedChildrenFixture", "timeoutMillis": 5000}}'.
	  reply := (self runSession at: 1) at: 'result' ]
		ensure: [ (Smalltalk at: #TestRunnerFixture) disarm ].
	self assert: { 0. 1. 0 } equals: { reply at: 'passed'. reply at: 'failed'. reply at: 'errors' }.
	rows := reply at: 'tests'.
	self assert: 1 equals: rows size.
	self assert: 'failed' equals: (rows first at: 'outcome').
	self assert: 'in child 1: the fork' equals: (rows first at: 'message')
]

{ #category : #'tests - test runs' }
ToolSessionTest >> testRunsTestsAndPassesTheJournalsSeam [
	"test.run (ADR-035 E.3, J.9; slice WS-MC2) in a session: a class's tests run isolated and are listed with name, outcome, message, stack and time, the counts beside them; the run passes the change journal's one seam once, a #testRun entry with the selection as text, the counts, #succeeded and the session's origin."
	| journal var replies var entries result run |
	journal := SharedQueue new: 16 producers: #many consumers: #one.
	ChangeJournal install: journal reference.
	[ (Smalltalk at: #TestRunnerFixture) arm.
	  connection queue: '{"id": 1, "op": "test.run", "args": {"class": "TestRunnerFixture", "timeoutMillis": 5000}}'.
	  (ToolSession on: connection) beWorkspace: 'wtoolsessiontests' named: 'tests'; run.
	  replies := connection sentObjects ]
		ensure: [
			(Smalltalk at: #TestRunnerFixture) disarm.
			ChangeJournal install: recorder ].
	entries := OrderedCollection new.
	[ journal isEmpty ] whileFalse: [ entries add: journal next ].
	result := (replies at: 1) at: 'result'.
	self assert: #(1 1 1 0) asArray equals: { result at: 'passed'. result at: 'failed'. result at: 'errors'. result at: 'skipped' }.
	self assert: 3 equals: (result at: 'selected').
	self assert: 5000 equals: (result at: 'limitMillis').
	self assert: #('Kernel-Tests.TestRunnerFixture>>testAlwaysPasses' 'Kernel-Tests.TestRunnerFixture>>testErrsWhenArmed' 'Kernel-Tests.TestRunnerFixture>>testFailsWhenArmed') asArray equals: ((result at: 'tests') collect: [ :each | each at: 'name' ]) asArray.
	self assert: #('passed' 'error' 'failed') asArray equals: ((result at: 'tests') collect: [ :each | each at: 'outcome' ]) asArray.
	self assert: 'TestRunnerFixture >> testFailsWhenArmed' equals: (((result at: 'tests') at: 3) at: 'stack') first.
	self assert: nil equals: (((result at: 'tests') at: 1) at: 'stack').
	run := entries detect: [ :each | each kind == #testRun ].
	self assert: 1 equals: (entries select: [ :each | each kind == #testRun ]) size.
	self assert: (run source includesSubstring: '"class":"TestRunnerFixture"').
	self assert: #(1 1 1 0) asArray equals: run counts asArray.
	self assert: #succeeded equals: run outcome.
	self assert: 'wtoolsessiontests' equals: run workspace
]

{ #category : #'tests - test runs' }
ToolSessionTest >> testRefusesATestRunItCannotSelect [
	"test.run's refusals before any test runs (ADR-035 E.3): badRequest for a mistyped argument, notFound for a class that is no test class, an unknown package and a selector no selected test has; the default selection — the application's tests — is empty without a project and says what to name; a run that ran nothing passes no seam but its own answer."
	| replies tags empty |
	connection queue: '{"id": 1, "op": "test.run", "args": {"class": 3}}'.
	connection queue: '{"id": 2, "op": "test.run", "args": {"kernel": "yes"}}'.
	connection queue: '{"id": 3, "op": "test.run", "args": {"timeoutMillis": 0}}'.
	connection queue: '{"id": 4, "op": "test.run", "args": {"class": "OrderedCollection"}}'.
	connection queue: '{"id": 5, "op": "test.run", "args": {"package": "No-Such-Package"}}'.
	connection queue: '{"id": 6, "op": "test.run", "args": {"class": "TestRunnerFixture", "selector": "testNoSuchTest"}}'.
	connection queue: '{"id": 7, "op": "test.run", "args": {}}'.
	replies := self runSession.
	tags := (replies copyFrom: 1 to: 6) collect: [ :each | (each at: 'error') at: 'tag' ].
	self assert: #('badRequest' 'badRequest' 'badRequest' 'notFound' 'notFound' 'notFound') asArray equals: tags asArray.
	empty := (replies at: 7) at: 'result'.
	self assert: 0 equals: (empty at: 'selected').
	self assert: #() asArray equals: (empty at: 'tests') asArray.
	self assert: ((empty at: 'note') includesSubstring: 'name a package or a class')
]

{ #category : #'support - views' }
ToolSessionTest >> watch: aSession view: aViewName items: anArray [
	"changes.watch through aSession's connection; answers the reply."
	^ self ask: aSession op: 'changes.watch' args: (self args: { 'view'. aViewName. 'items'. anArray })
]

{ #category : #'support - views' }
ToolSessionTest >> methodItem: aSelector [
	"A changes.watch item: the method aSelector of ToolSessionEditFixture's instance side."
	^ self args: { 'kind'. 'method'. 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'selector'. aSelector }
]

{ #category : #'tests - views' }
ToolSessionTest >> testAViewRegistersWhatItShowsAndHearsItsChangesByAnyWriter [
	"changes.watch { view, items } (ADR-035 K.2, K.3; slice WS-MV2): the view registers the aspects it shows and answers how many and the base seq; a change of a registered aspect by any writer is pushed as changes.changed with the stream's fields, the view and the aspect it touched, a change of another method not; items that leave an aspect out drop it, so that its next change reaches the view no more; a view that is no name, an aspect without the names its kind needs and an unknown kind are badRequests."
	| var session var reply var notices var result |
	[ session := ToolSession on: connection.
	self install: 'toolViewed ^ 0' in: ToolSessionEditFixture.
	reply := self watch: session view: 'browser' items: { self methodItem: 'toolViewed' }.
	result := reply at: 'result'.
	self assert: { 'browser'. 1 } equals: { result at: 'view'. result at: 'count' }.
	self assert: (result at: 'seq') isInteger.
	ChangeJournal writer: 'browser session 9' during: [ self install: 'toolViewed ^ 1' in: ToolSessionEditFixture ].
	self install: 'toolUnviewed ^ 1' in: ToolSessionEditFixture.
	SystemChangeNotifier flush.
	self assert: session pump.
	notices := self events: 'changes.changed' on: connection.
	self assert: 1 equals: notices size.
	self assert: { 'browser'. 'methodChanged'. 'toolViewed'. 'browser session 9'. 'method'. 'toolViewed' }
		equals: { notices first at: 'view'. notices first at: 'kind'. notices first at: 'selector'. notices first at: 'origin'. (notices first at: 'aspect') at: 'kind'. (notices first at: 'aspect') at: 'selector' }.
	self assert: (notices first at: 'seq') > (result at: 'seq').
	reply := self watch: session view: 'browser' items: { self methodItem: 'toolViewed' }.
	self assert: 1 equals: ((reply at: 'result') at: 'count').
	reply := self watch: session view: 'browser' items: #().
	self assert: 0 equals: ((reply at: 'result') at: 'count').
	self install: 'toolViewed ^ 2' in: ToolSessionEditFixture.
	SystemChangeNotifier flush.
	self assert: session pump.
	self assert: 1 equals: (self events: 'changes.changed' on: connection) size.
	self assert: 'badRequest' equals: ((self errorOf: (self watch: session view: 'a view' items: #())) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self watch: session view: 'browser' items: { self args: { 'kind'. 'method'. 'class'. 'ToolSessionEditFixture' } })) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self watch: session view: 'browser' items: { self args: { 'kind'. 'nothing' } })) at: 'tag') ]
		ensure: [
			session isNil ifFalse: [ session releaseRegistrations ].
			self removeSelector: #toolViewed from: ToolSessionEditFixture.
			self removeSelector: #toolUnviewed from: ToolSessionEditFixture.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testAViewThatMissesNoticesIsToldByAGap [
	"A view's queue holds changeQueueCapacity items (slice WS-MV2): what it has no room for is counted by the registry and pushed as changes.gap { view, lost } — marked at once in the queue's last place, the rest once the page drained the queue and the notifier flushed —, after which the page reloads what the view shows; every notice is either delivered or counted, none lost silently."
	| var session var method var gaps |
	[ session := ToolSession on: connection.
	method := Compiler compile: 'toolFlooded ^ 0' in: ToolSessionEditFixture classified: #checks.
	self watch: session view: 'browser' items: { self args: { 'kind'. 'protocols'. 'class'. 'ToolSessionEditFixture'. 'side'. 'instance' } }.
	1 to: ToolSession changeQueueCapacity // 2 + 10 do: [ :each |
		ToolSessionEditFixture addSelector: #toolFlooded withMethod: method.
		ToolSessionEditFixture removeSelector: #toolFlooded ].
	SystemChangeNotifier flush.
	self assert: session pump.
	SystemChangeNotifier flush.
	self assert: session pump.
	gaps := self events: 'changes.gap' on: connection.
	self assert: gaps notEmpty.
	self assert: (gaps allSatisfy: [ :each | (each at: 'view') = 'browser' and: [ (each at: 'lost') > 0 ] ]).
	self assert: 2 * (ToolSession changeQueueCapacity // 2 + 10)
		equals: (self events: 'changes.changed' on: connection) size + (gaps inject: 0 into: [ :sum :each | sum + (each at: 'lost') ]) ]
		ensure: [
			session isNil ifFalse: [ session releaseRegistrations ].
			self removeSelector: #toolFlooded from: ToolSessionEditFixture.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testANewMethodsSaveIsRefusedWhenTheMethodAppearedMeanwhile [
	"code.save { absent: true } (ADR-035 K.3; slice WS-MV2): a New method pane's save, whose base is the method's absence, is refused stale { exists: true } by the manager's turn when another writer made the method since, the image unchanged; a save of a method nobody made goes through; absent with an epoch, and an absent that is no Boolean, are badRequests."
	| var session var reply var error |
	[ session := ToolSession on: connection.
	self install: 'toolAppeared ^ #theirs' in: ToolSessionEditFixture.
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. 'toolAppeared ^ #mine'. 'category'. 'checks'. 'absent'. true }).
	error := self errorOf: reply.
	self assert: { 'stale'. true } equals: { error at: 'tag'. error at: 'exists' }.
	self assert: #theirs equals: ToolSessionEditFixture new toolAppeared.
	reply := self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. 'toolAbsentSaved ^ #mine'. 'category'. 'checks'. 'absent'. true }).
	self assert: 'toolAbsentSaved' equals: ((reply at: 'result') at: 'selector').
	self assert: #mine equals: ToolSessionEditFixture new toolAbsentSaved.
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. 'toolAbsentSaved ^ 1'. 'absent'. true. 'epoch'. 3 }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.save' args: (self args: { 'class'. 'ToolSessionEditFixture'. 'side'. 'instance'. 'source'. 'toolAbsentSaved ^ 1'. 'absent'. 'yes' }))) at: 'tag') ]
		ensure: [
			self removeSelector: #toolAppeared from: ToolSessionEditFixture.
			self removeSelector: #toolAbsentSaved from: ToolSessionEditFixture.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testAClassPaneSavesAgainstItsBase [
	"code.defineClass's bases (ADR-035 K.3; slice WS-MV2): a header change naming base { definition, comment } — what code.class answered when the pane loaded — is refused stale with the class's definition and comment now once another writer changed either, nothing changed, and goes through on the new base; a New class pane's save with absent: true is refused stale { exists: true } when a class is bound to its name, and defines a class nobody made; absent with newVersion or with a base, and a base that is no { definition, comment }, are badRequests."
	| session package name fresh keys var info var error var reply |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'MV2Based') asString.
	fresh := (self freshName: 'MV2Fresh') asString.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''alpha'' ], #category : ''MV2'''.
	[ self define: (self header: name keys: keys) in: package through: session.
	info := (self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	reply := self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. info at: 'definition'. 'comment'. 'Changed by another writer.' }).
	self assert: 'classChanged' equals: ((reply at: 'result') at: 'change').
	error := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. info at: 'definition'. 'comment'. 'Mine.'. 'base'. (self args: { 'definition'. info at: 'definition'. 'comment'. info at: 'comment' }) })).
	self assert: { 'stale'. 'Changed by another writer.'. info at: 'definition' } equals: { error at: 'tag'. error at: 'comment'. error at: 'definition' }.
	self assert: 'Changed by another writer.' equals: (Smalltalk at: name asSymbol) comment.
	reply := self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. info at: 'definition'. 'comment'. 'Mine.'. 'base'. (self args: { 'definition'. error at: 'definition'. 'comment'. error at: 'comment' }) }).
	self assert: 'classChanged' equals: ((reply at: 'result') at: 'change').
	self assert: 'Mine.' equals: (Smalltalk at: name asSymbol) comment.
	error := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'comment'. 'A new one.'. 'absent'. true })).
	self assert: { 'stale'. true } equals: { error at: 'tag'. error at: 'exists' }.
	self assert: 'Mine.' equals: (Smalltalk at: name asSymbol) comment.
	reply := self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: fresh keys: keys. 'comment'. 'A new one.'. 'absent'. true }).
	self assert: 'classDefined' equals: ((reply at: 'result') at: 'change').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'absent'. true. 'newVersion'. true }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'absent'. true. 'base'. (self args: { 'definition'. 'x'. 'comment'. 'y' }) }))) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'base'. 'x' }))) at: 'tag') ]
		ensure: [
			self ask: session op: 'code.removeClass' args: (self args: { 'name'. fresh }).
			self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testListsTheStreamNewestFirstWithTheVersionsOfAChange [
	"changes.list { limit? } and changes.versions { seq } (ADR-035 K.3, the Changes view; slice WS-MV2): the ring's latest records newest first, with the stream's fields, and the seq published last; a record's versions — the source the change installed and the one it replaced —; a seq that is no positive Integer a badRequest, one the ring does not hold notFound, a limit beyond the ring's capacity a badRequest. The ring still has what an earlier run of the test in the same session changed, so the test looks at the records after its base."
	| var session var base var listed var mine var versions var reply |
	[ session := ToolSession on: connection.
	base := SystemChangeNotifier latestSeq.
	self install: 'toolListed ^ 1' in: ToolSessionEditFixture.
	self install: 'toolListed ^ 2' in: ToolSessionEditFixture.
	SystemChangeNotifier flush.
	listed := (self ask: session op: 'changes.list' args: (self args: { 'limit'. 50 })) at: 'result'.
	self assert: (listed at: 'seq') >= ((listed at: 'changes') first at: 'seq').
	mine := (listed at: 'changes') select: [ :each | (each at: 'selector') = 'toolListed' and: [ (each at: 'seq') > base ] ].
	self assert: #('methodChanged' 'methodAdded') asArray equals: (mine collect: [ :each | each at: 'kind' ]) asArray.
	self assert: ((mine at: 1) at: 'seq') > ((mine at: 2) at: 'seq').
	versions := (self ask: session op: 'changes.versions' args: (self args: { 'seq'. (mine at: 1) at: 'seq' })) at: 'result'.
	self assert: { 'toolListed ^ 2'. 'toolListed ^ 1'. 'methodChanged' } equals: { versions at: 'source'. versions at: 'previous'. versions at: 'kind' }.
	versions := (self ask: session op: 'changes.versions' args: (self args: { 'seq'. (mine at: 2) at: 'seq' })) at: 'result'.
	self assert: { 'toolListed ^ 1'. nil } equals: { versions at: 'source'. versions at: 'previous' }.
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'changes.versions' args: (self args: { 'seq'. 0 }))) at: 'tag').
	reply := self ask: session op: 'changes.versions' args: (self args: { 'seq'. (listed at: 'seq') + 1000 }).
	self assert: 'notFound' equals: ((self errorOf: reply) at: 'tag').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'changes.list' args: (self args: { 'limit'. SystemChangeNotifier ringCapacity + 1 }))) at: 'tag') ]
		ensure: [
			self removeSelector: #toolListed from: ToolSessionEditFixture.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testMarksWhatTheWorkspacesDependOn [
	"changes.marks (ADR-035 K.3, the marks; slice WS-MV2): what an MCP workspace's registrations name, by owner — the workspace, the class of a method's registration and its package, the method as 'Class side selector', a whole class's coarse registration —; a tab's view's registrations mark nothing. Since slice WS-MV3b (WS-MV2's review) a whole class's entry names that registration's owners alone: another workspace's registration of one of its methods marks the class, not the whole class."
	| var queue var dependent var other var session var marks |
	[ queue := SharedQueue new: 10.
	dependent := CodeDependent workspace: 'wMarks' notifying: queue reference.
	other := CodeDependent workspace: 'wMarksOther' notifying: (SharedQueue new: 10) reference.
	(CodeAspect method: #toolMarked class: #ToolSessionEditFixture side: #instance) addDependent: dependent.
	(CodeAspect wholeClass: #ToolSessionValueFixture) addDependent: dependent.
	(CodeAspect method: #toolOther class: #ToolSessionValueFixture side: #instance) addDependent: other.
	session := ToolSession on: connection.
	self watch: session view: 'browser' items: { self args: { 'kind'. 'definition'. 'class'. 'ToolSessionInspectFixture' } }.
	marks := (self ask: session op: 'changes.marks' args: Dictionary new) at: 'result'.
	self assert: ((marks at: 'workspaces') includes: 'workspace wMarks').
	self assert: (((marks at: 'classes') at: 'ToolSessionEditFixture') includes: 'workspace wMarks').
	self assert: (((marks at: 'methods') at: 'ToolSessionEditFixture instance toolMarked') includes: 'workspace wMarks').
	self assert: (((marks at: 'packages') at: 'Web-Tools') includes: 'workspace wMarks').
	self assert: #('workspace wMarks') asArray equals: ((marks at: 'wholeClasses') at: 'ToolSessionValueFixture').
	self assert: (((marks at: 'classes') at: 'ToolSessionValueFixture') includes: 'workspace wMarksOther').
	self deny: ((marks at: 'classes') includesKey: 'ToolSessionInspectFixture') ]
		ensure: [
			session isNil ifFalse: [ session releaseRegistrations ].
			SystemChangeNotifier releaseDependent: 'workspace wMarksOther'.
			SystemChangeNotifier releaseDependent: 'workspace wMarks'.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testActivityWantsAListener [
	"activity.subscribe (ADR-035 K.3; slice WS-MV2) subscribes with the listener actor, which a session the test makes has none of: unavailable."
	self assert: 'unavailable' equals: ((self errorOf: (self ask: (ToolSession on: connection) op: 'activity.subscribe' args: Dictionary new)) at: 'tag')
]

{ #category : #'tests - views' }
ToolSessionTest >> testASaveOnAnEpochBeforeANewVersionIsStale [
	"A new version that brings its own methods replaces every method of the class (WS-MV2's review, M1; SystemChangeNotifier class >> replacesMethods:): a save of one of them on an epoch read before is refused stale — as a save after another writer's method save is —, the new version's method kept."
	| session package name keys var epoch var refusal |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'MV2Versioned') asString.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''a'' ], #category : ''MV2'''.
	[ self assert: 'classDefined' equals: (((self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'comment'. 'x'. 'methods'. { self args: { 'side'. 'instance'. 'source'. 'area ^ 1'. 'category'. 'geometry' } } })) at: 'result') at: 'change').
	epoch := RuntimeDiagnostics codeModificationEpoch.
	self assert: 'classVersioned' equals: (((self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: ', #superclass : #IdentityObject, #instVars : [ ''a'', ''b'' ], #category : ''MV2'''. 'comment'. 'x'. 'newVersion'. true. 'methods'. { self args: { 'side'. 'instance'. 'source'. 'area ^ 2'. 'category'. 'geometry' } } })) at: 'result') at: 'change').
	refusal := PackageManager apply: (MethodSave className: name asSymbol side: #instance source: 'area ^ 3' category: 'geometry' epoch: epoch) ifRefused: [ :each | each ].
	self assert: refusal isRefusal.
	self assert: #stale equals: refusal tag.
	self assert: 2 equals: (Smalltalk at: name asSymbol) new area ]
		ensure: [
			self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testASaveOnAnEpochBeforeARemovalAndARedefinitionIsStale [
	"A class removed and defined again under its name replaces every method of the class (WS-MV2's review, M1): a save of one of them on an epoch read before the removal is refused stale, the redefinition's method kept."
	| session package name keys var epoch var refusal |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'MV2Redefined') asString.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''a'' ], #category : ''MV2'''.
	[ self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'comment'. 'x'. 'methods'. { self args: { 'side'. 'instance'. 'source'. 'area ^ 1'. 'category'. 'geometry' } } }).
	self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'area ^ 11'. 'category'. 'geometry' }).
	epoch := RuntimeDiagnostics codeModificationEpoch.
	self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	self assert: 'classDefined' equals: (((self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. self header: name keys: keys. 'comment'. 'x'. 'methods'. { self args: { 'side'. 'instance'. 'source'. 'area ^ 2'. 'category'. 'geometry' } } })) at: 'result') at: 'change').
	refusal := PackageManager apply: (MethodSave className: name asSymbol side: #instance source: 'area ^ 3' category: 'geometry' epoch: epoch) ifRefused: [ :each | each ].
	self assert: refusal isRefusal.
	self assert: #stale equals: refusal tag.
	self assert: 2 equals: (Smalltalk at: name asSymbol) new area ]
		ensure: [
			self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testAClassPaneSaveOverARemovedClassIsAConflict [
	"A class pane's save naming its base, its class removed since, is refused stale { removed: true } and defines nothing (WS-MV2's review, m1): never a class made again silently."
	| session package name keys var info var error |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'MV2Removed') asString.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''a'' ], #category : ''MV2'''.
	[ self define: (self header: name keys: keys) in: package through: session.
	info := (self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
	error := self errorOf: (self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. info at: 'definition'. 'comment'. 'Mine.'. 'base'. (self args: { 'definition'. info at: 'definition'. 'comment'. info at: 'comment'. 'state'. info at: 'state' }) })).
	self assert: { 'stale'. true. nil } equals: { error at: 'tag'. error at: 'removed'. error at: 'definition' }.
	self deny: (Smalltalk includesKey: name asSymbol) ]
		ensure: [ self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - views' }
ToolSessionTest >> testTheManagerComparesAClassBaseInItsTurn [
	"A class pane's base reaches PackageManager's turn (WS-MV2's review, m5): code.class answers state, the class's deciding parts as the manager compares them (PackageManager classStateOf:); a header change expecting the class's entry { 'class <name>'. state. comment } (the expectation list shared with the MCP endpoint since the merge with slice WS-MV3) is refused stale when the comment is no longer the base's, and applied when both are."
	| session package name keys var info var state var refusal var outcome |
	session := ToolSession on: connection.
	package := self scratchPackageIn: session.
	name := (self freshName: 'MV2Turn') asString.
	keys := ', #superclass : #IdentityObject, #instVars : [ ''a'' ], #category : ''MV2'''.
	[ self define: (self header: name keys: keys) in: package through: session.
	info := (self ask: session op: 'code.class' args: (self args: { 'name'. name })) at: 'result'.
	state := PackageManager classStateOf: name.
	self assert: state equals: (info at: 'state').
	refusal := PackageManager apply: (ClassUpdate className: name asSymbol definition: (info at: 'definition') comment: 'Mine.') origin: nil writer: nil filesFollow: false expecting: { { 'class ', name. state. 'Not the comment.' } asReadOnlyCopy } asReadOnlyCopy ifRefused: [ :each | each ].
	self assert: refusal isRefusal.
	self assert: #stale equals: refusal tag.
	self assert: (info at: 'comment') equals: (Smalltalk at: name asSymbol) comment.
	outcome := PackageManager apply: (ClassUpdate className: name asSymbol definition: (info at: 'definition') comment: 'Mine.') origin: nil writer: nil filesFollow: false expecting: { { 'class ', name. state. info at: 'comment' } asReadOnlyCopy } asReadOnlyCopy ifRefused: [ :each | each ].
	self deny: outcome isRefusal.
	self assert: 'Mine.' equals: (Smalltalk at: name asSymbol) comment ]
		ensure: [
			self ask: session op: 'code.removeClass' args: (self args: { 'name'. name }).
			self ask: session op: 'code.removePackage' args: (self args: { 'name'. package }) ]
]

{ #category : #'tests - activity' }
ToolSessionTest >> testNamesTheWorkspacesOfAgentsByTheirNumbers [
	"server.workspaces {}: the listener's { handle. session number } as { workspace, session }, by which the page calls a workspace everywhere by its number; unavailable without a listener."
	| listener session answer |
	self assert: 'unavailable' equals: ((self errorOf: (self ask: (ToolSession on: connection) op: 'server.workspaces' args: Dictionary new)) at: 'tag').
	listener := Actor spawn: ToolSessionListenerFixture.
	session := ToolSession on: connection.
	session listener: listener reference.
	answer := [ ((self ask: session op: 'server.workspaces' args: Dictionary new) at: 'result') at: 'workspaces' ] ensure: [ listener close ].
	self assert: 1 equals: answer size.
	self assert: 'w00000000000000ab' equals: (answer first at: 'workspace').
	self assert: 5 equals: (answer first at: 'session')
]

{ #category : #'tests - approvals' }
ToolSessionTest >> testGrantsAreListedGivenAndRevokedFromTheTab [
	"The grants of the administrator's decision D145 (slice WS-MV7), the listener played by ToolSessionListenerFixture: an overwrite's approval asked for a Claude Code session lists its third choice, grant, and approvals.answer with it puts { number. #grant. the tab's session number } on the endpoint's queue; a grant the endpoint recorded is listed by approvals.list (grants) and pushed as an approval event of kind granted; approvals.revoke puts { number. #revoke. the tab's session number } on the queue — notFound for no such grant, refused for a session that is no live tab's, badRequest without a number —; the endpoint's end of it is pushed as grantEnded and the list is empty again."
	| listener answers var session var record var list var event var grant |
	listener := Actor spawn: ToolSessionListenerFixture.
	answers := SharedQueue new: 4.
	session := nil.
	[ (listener reference request: #adoptMcpApprovals: with: answers reference) value.
	record := { 3. #write. 'w00000000000000ab'. 2. 'save_method'. 'Claude, in workspace 2, would replace code another writer changed last'. { 'replace'. 'keep'. 'replaces theirs'. 'theirs stays'. 'replace, and don''t ask again for this session'. 'and this session asks no more' } asReadOnlyCopy. 0. 600000. #pending. nil } asReadOnlyCopy.
	listener reference send: #approvalAsked: with: record.
	session := ToolSession on: connection.
	session graceMillis: 200; connections: self; cancelGraceMillis: 120000.
	session
		serveAs: 900000 + (self identityHash \\ 99991)
		token: (SessionToken withText: ToolSessionListenerFixture liveTabId)
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 3 initial: nil).
	session listener: listener reference.
	list := ((self ask: session op: 'approvals.subscribe' args: Dictionary new) at: 'result').
	self assert: 'replace, and don''t ask again for this session' equals: (((list at: 'approvals') first at: 'choices') at: 'grant').
	self assert: (list at: 'grants') isEmpty.
	self assert: 'replace, and don''t ask again for this session' equals: (((self ask: session op: 'approvals.answer' args: (Dictionary new at: 'approval' put: 3; at: 'decision' put: 'replace, and don''t ask again for this session'; yourself)) at: 'result') at: 'decision').
	self assert: { 3. #grant. ToolSessionListenerFixture liveTabNumber } equals: answers next asArray.
	listener reference send: #grantGiven: with: { 11. 'mv7-tab-session'. 2. 'browser session 7'. 0. 3 } asReadOnlyCopy.
	(listener reference request: #standingGrants) value.
	session pump.
	event := (connection sentObjects select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'approval' ]) last.
	self assert: 'granted' equals: ((event at: 'data') at: 'kind').
	self assert: 11 equals: (((event at: 'data') at: 'grant') at: 'grant').
	grant := ((self ask: session op: 'approvals.list' args: Dictionary new) at: 'result') at: 'grants'.
	self assert: 1 equals: grant size.
	self assert: 'mv7-tab-session' equals: (grant first at: 'client').
	self assert: 3 equals: (grant first at: 'approval').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'approvals.revoke' args: Dictionary new)) at: 'tag').
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'approvals.revoke' args: (Dictionary new at: 'grant' put: 12; yourself))) at: 'tag').
	self assert: 'refused' equals: ((self errorOf: (self ask: ((ToolSession on: connection) listener: listener reference; yourself) op: 'approvals.revoke' args: (Dictionary new at: 'grant' put: 11; yourself))) at: 'tag').
	self assert: 11 equals: (((self ask: session op: 'approvals.revoke' args: (Dictionary new at: 'grant' put: 11; yourself)) at: 'result') at: 'grant').
	self assert: { 11. #revoke. ToolSessionListenerFixture liveTabNumber } equals: answers next asArray.
	listener reference send: #grantEnded:how: with: 11 with: #revoked.
	(listener reference request: #standingGrants) value.
	session pump.
	event := (connection sentObjects select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'approval' ]) last.
	self assert: 'grantEnded' equals: ((event at: 'data') at: 'kind').
	self assert: 'revoked' equals: ((event at: 'data') at: 'how').
	self assert: (((self ask: session op: 'approvals.list' args: Dictionary new) at: 'result') at: 'grants') isEmpty ]
		ensure: [
			session isNil ifFalse: [ session finish ].
			listener close ]
]

{ #category : #'tests - approvals' }
ToolSessionTest >> testApprovalsAreListedAndAnsweredFromTheTab [
	"The browser page's approvals (ADR-035 K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b), the listener played by ToolSessionListenerFixture: approvals.subscribe answers the pending approvals described — number, tool, the dialog's text, the choices — and pushes each later one as an approval event; approvals.answer with another decision than the approval's choices is a badRequest, with replace it is taken — the endpoint's queue gets { number. #yes. the tab's session number } —, a second answer is refused answered, an unknown approval notFound; a session that is no live tab's is refused; without a listener every approvals operation is unavailable."
	| listener answers var session var record var list var reply var event |
	self assert: 'unavailable' equals: ((self errorOf: (self ask: (ToolSession on: connection) op: 'approvals.subscribe' args: Dictionary new)) at: 'tag').
	self assert: 'unavailable' equals: ((self errorOf: (self ask: (ToolSession on: connection) op: 'approvals.answer' args: Dictionary new)) at: 'tag').
	listener := Actor spawn: ToolSessionListenerFixture.
	answers := SharedQueue new: 4.
	session := nil.
	[ (listener reference request: #adoptMcpApprovals: with: answers reference) value.
	record := { 3. #write. 'w00000000000000ab'. 2. 'save_method'. 'Claude, in workspace 2, would replace code another writer changed last'. { 'replace'. 'keep'. 'replaces theirs'. 'theirs stays' } asReadOnlyCopy. 0. 600000. #pending. nil } asReadOnlyCopy.
	listener reference send: #approvalAsked: with: record.
	session := ToolSession on: connection.
	session graceMillis: 200; connections: self; cancelGraceMillis: 120000.
	session
		serveAs: 900000 + (self identityHash \\ 99991)
		token: (SessionToken withText: ToolSessionListenerFixture liveTabId)
		queue: (SharedQueue new: 16)
		control: (SharedStorage size: 3 initial: nil).
	session listener: listener reference.
	list := ((self ask: session op: 'approvals.subscribe' args: Dictionary new) at: 'result') at: 'approvals'.
	self assert: 1 equals: list size.
	self assert: 3 equals: (list first at: 'approval').
	self assert: 'save_method' equals: (list first at: 'tool').
	self assert: 'replace' equals: ((list first at: 'choices') at: 'yes').
	self assert: 'pending' equals: (list first at: 'state').
	self assert: 'badRequest' equals: ((self errorOf: (self ask: session op: 'approvals.answer' args: (Dictionary new at: 'approval' put: 3; at: 'decision' put: 'maybe'; yourself))) at: 'tag').
	reply := (self ask: session op: 'approvals.answer' args: (Dictionary new at: 'approval' put: 3; at: 'decision' put: 'replace'; yourself)) at: 'result'.
	self assert: 'replace' equals: (reply at: 'decision').
	self assert: { 3. #yes. ToolSessionListenerFixture liveTabNumber } equals: answers next asArray.
	self assert: 'answered' equals: ((self errorOf: (self ask: session op: 'approvals.answer' args: (Dictionary new at: 'approval' put: 3; at: 'decision' put: 'keep'; yourself))) at: 'tag').
	self assert: 'notFound' equals: ((self errorOf: (self ask: session op: 'approvals.answer' args: (Dictionary new at: 'approval' put: 8; at: 'decision' put: 'keep'; yourself))) at: 'tag').
	listener reference send: #approvalAsked: with: ({ 4 }, (record copyFrom: 2 to: record size)) asReadOnlyCopy.
	(listener reference request: #pendingApprovals) value.
	session pump.
	event := (connection sentObjects select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'approval' ]) last.
	self assert: 'asked' equals: ((event at: 'data') at: 'kind').
	self assert: 4 equals: (((event at: 'data') at: 'approval') at: 'approval').
	self assert: 'refused' equals: ((self errorOf: (self ask: ((ToolSession on: connection) listener: listener reference; yourself) op: 'approvals.answer' args: (Dictionary new at: 'approval' put: 4; at: 'decision' put: 'replace'; yourself))) at: 'tag') ]
		ensure: [
			session isNil ifFalse: [ session finish ].
			listener close ]
]

{ #category : #support }
ToolSessionTest >> replace: anOldString with: aNewString in: aText [
	"aText with its first anOldString made aNewString."
	| at |
	at := aText indexOfSubstring: anOldString.
	self assert: at > 0.
	^ (aText copyFrom: 1 to: at - 1), aNewString, (aText copyFrom: at + anOldString size to: aText size)
]

{ #category : #support }
ToolSessionTest >> request: id op: anOperation args: someArguments [
	"The JSON text of one request."
	^ Json render: (Dictionary new at: 'id' put: id; at: 'op' put: anOperation; at: 'args' put: someArguments; yourself)
]

{ #category : #tests }
ToolSessionTest >> testAChangeOnDiskRefusesASaveAndLoadFromDiskTakesItIn [
	"ADR-035 K.7, K.8 (slice WS-MV5): with a sources writer whose bases are taken, a method edited on disk refuses a save of its class before any effect (conflict, the file named) and is listed by code.diskChanges with the disk's source; code.loadFromDisk with the hash code.diskChanges answered takes the disk's version in — under the writer disk —, writing nothing; one with another hash takes nothing (changedAgain); after it a save goes through and is written."
	| files path |
	files := RecordingFiles new.
	path := '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	[ | session reply error listed file target loaded |
	self install: 'toolOnDisk
	^ #image' in: ToolSessionEditFixture.
	files at: path put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	files takeBases.
	files at: path put: (self replace: '^ #image' with: '^ #disk' in: (files textAt: path)).
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolOnDisk ^ #mine' category: 'checks' epoch: nil).
	connection queue: (self request: 2 op: 'code.diskChanges' args: Dictionary new).
	session step; step.
	error := self errorOf: (connection sentObjects at: 1).
	self assert: 'conflict' equals: (error at: 'tag').
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (error at: 'files').
	self assert: #image equals: ToolSessionEditFixture new toolOnDisk.
	listed := ((connection sentObjects at: 2) at: 'result') at: 'files'.
	self assert: 1 equals: listed size.
	file := listed at: 1.
	target := (file at: 'targets') at: 1.
	self assert: 'ToolSessionEditFixture >> toolOnDisk' equals: (target at: 'key').
	self assert: 'disk' equals: (target at: 'state').
	self assert: ((target at: 'disk') includesSubstring: '^ #disk').
	connection queue: (self request: 3 op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: { Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: 'h-stale'; yourself }; yourself)).
	connection queue: (self request: 4 op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: { Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself }; yourself)).
	session step; step.
	self assert: 'changedAgain' equals: (((((connection sentObjects at: 3) at: 'result') at: 'files') at: 1) at: 'state').
	loaded := (connection sentObjects at: 4) at: 'result'.
	self assert: 'adopted' equals: (((loaded at: 'files') at: 1) at: 'state').
	self assert: #() asArray equals: (loaded at: 'refused').
	self assert: #() asArray equals: (loaded at: 'written').
	self assert: #disk equals: ToolSessionEditFixture new toolOnDisk.
	self assert: 'disk' equals: (SystemChangeNotifier lastWriterOf: #ToolSessionEditFixture side: #instance selector: #toolOnDisk).
	connection queue: (self saveRequest: 5 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolOnDisk ^ #mine' category: 'checks' epoch: nil).
	session step.
	reply := (connection sentObjects at: 5) at: 'result'.
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (reply at: 'written').
	self assert: ((files textAt: path) includesSubstring: '^ #mine') ]
		ensure: [ self removeSelector: #toolOnDisk from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testAPackageStChangedOnDiskIsTakenInAsARedefinition [
	"Slice WS-K45 (ADR-035 K.8; WS-K42's point 6 changed): a package.st edited on disk — its comment and a requirement more — refuses the package's redefinition before effect (conflict, the file named) and is listed by code.diskChanges as the target package <name>; code.loadFromDisk takes its requirements and comment in as a redefinition under the writer disk, writing nothing, and the redefinition goes through after it. A package.st that differs in its formatting alone is no change. One naming a package the registry does not hold, or making a cycle, is refused with the manager's text and left untaken — the record as it was, the file still listed —; one removed on disk is not taken in either: the package stays."
	| files session package other path dir var seq var listed var target var loaded var refused var record |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	other := (self freshName: 'K45Other') asString.
	path := '/sources/', package, '/package.st'.
	dir := package, '/package.st'.
	[ files takeBases.
	files at: path put: '"Edited on disk."
Package {
	#name : #''', package, ''',
	#requires : [ ''Kernel-Objects'', ''Kernel-Collections'' ]
}
'.
	refused := self errorOf: (self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'comment'. 'Not over the disk.' })).
	self assert: 'conflict' equals: (refused at: 'tag').
	self assert: { dir } equals: (refused at: 'files') asArray.
	listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
	self assert: 1 equals: listed size.
	target := ((listed at: 1) at: 'targets') at: 1.
	self assert: { 'package ', package. 'package'. 'disk' } equals: { target at: 'key'. target at: 'kind'. target at: 'state' }.
	self assert: ((target at: 'image') includesSubstring: 'A scratch package of ToolSessionTest.').
	seq := SystemChangeNotifier latestSeq.
	loaded := (self ask: session op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: { Dictionary new at: 'path' put: dir; at: 'hash' put: ((listed at: 1) at: 'hash'); yourself }; yourself)) at: 'result'.
	self assert: 'adopted' equals: (((loaded at: 'files') at: 1) at: 'state').
	self assert: #() asArray equals: (loaded at: 'refused').
	self assert: #() asArray equals: (loaded at: 'written').
	record := PackageManager packageNamed: package asSymbol.
	self assert: { #(#'Kernel-Objects' #'Kernel-Collections') asArray. 'Edited on disk.' } equals: { record requires asArray. record comment }.
	SystemChangeNotifier flush.
	self assert: (((SystemChangeNotifier changesSince: seq) at: 2) anySatisfy: [ :each | each kind == #packageChanged and: [ each writer = 'disk' ] ]).
	self assert: #() asArray equals: (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files').
	self assert: 'packageChanged' equals: (((self ask: session op: 'code.definePackage' args: (self args: { 'name'. package. 'redefine'. true. 'comment'. 'Edited on disk.
And in the image.' })) at: 'result') at: 'change').
	"The same record in another formatting: no change on disk."
	files takeBases.
	files at: path put: 'Package { #name : #''', package, ''', #requires : [ #''Kernel-Objects'', #''Kernel-Collections'' ], #comment : ''Edited on disk.
And in the image.'' }'.
	self assert: #() asArray equals: (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files').
	"An unknown requirement, then a cycle: refused with the manager's texts, nothing taken in, the file still listed."
	self ask: session op: 'code.definePackage' args: (self args: { 'name'. other. 'requires'. { package } }).
	#( #('No-Such-Package' 'No-Such-Package') #(nil ', which requires ') ) do: [ :case | | required |
		required := (case at: 1) ifNil: [ other ].
		files at: path put: 'Package { #name : #''', package, ''', #requires : [ #''Kernel-Objects'', #''', required, ''' ] }'.
		listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
		loaded := (self ask: session op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: { Dictionary new at: 'path' put: dir; at: 'hash' put: ((listed at: 1) at: 'hash'); yourself }; yourself)) at: 'result'.
		self assert: 'remaining' equals: (((loaded at: 'files') at: 1) at: 'state').
		self assert: 1 equals: (loaded at: 'refused') size.
		self assert: 'package ', package equals: (((loaded at: 'refused') at: 1) at: 'target').
		self assert: ((((loaded at: 'refused') at: 1) at: 'text') includesSubstring: (case at: 2)) description: (((loaded at: 'refused') at: 1) at: 'text').
		self assert: #(#'Kernel-Objects' #'Kernel-Collections') asArray equals: (PackageManager packageNamed: package asSymbol) requires asArray.
		self assert: 1 equals: (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files') size ].
	"Removed on disk: not taken in, the package stays."
	files remove: path.
	listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
	self assert: ((((listed at: 1) at: 'targets') at: 1) at: 'disk') isNil.
	loaded := (self ask: session op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: { Dictionary new at: 'path' put: dir; at: 'hash' put: nil; yourself }; yourself)) at: 'result'.
	self assert: 'remaining' equals: (((loaded at: 'files') at: 1) at: 'state').
	self assert: ((((loaded at: 'refused') at: 1) at: 'text') includesSubstring: 'stays in the image').
	self assert: (PackageManager packageNamed: package asSymbol) notNil ]
		ensure: [
			PackageManager apply: (PackageRemoval name: other asSymbol) ifRefused: [ :each | each ].
			PackageManager apply: (PackageRemoval name: package asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #tests }
ToolSessionTest >> testAHeaderOnDiskTakesNoValuesUnasked [
	"ADR-035 K.8, §28.3, D274: code.loadFromDisk of files of which one leaves out an instance variable that has values, and
	another has a new one in the place of an old one, takes nothing of any file in and answers a question for each, with the
	numbers; check says what would happen and does nothing. With renamed and removed both are taken in, each header with the
	files' versions of the methods that use the variable: the values stay under the new name, and a method that the files left
	as it was gets the name by itself, in its file too. Where nobody has a value nothing is asked. A method that still uses what
	goes keeps the header out and is named, and so does a number that is too small by then."
	| files session package account savings note write load taken kept var error var result path |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	account := (self freshName: 'DiskAccount') asString.
	savings := (self freshName: 'DiskSavings') asString.
	note := (self freshName: 'DiskNote') asString.
	path := [ :name | '/sources/', package, '/', name, '.class.st' ].
	#(0 1 2) with: { ', #superclass : #IdentityObject, #instVars : [ ''owner'', ''ceiling'' ]'. ', #superclass : #', account, ', #instVars : [ ''rate'' ]'. ', #superclass : #IdentityObject, #instVars : [ ''hue'', ''size'', ''text'' ]' } do: [ :index :keys |
		self define: (self header: ({ account. savings. note } at: index + 1) keys: keys , ', #category : ''', package, '''') in: package through: session ].
	{ account -> 'fee ^ ceiling * 2'. savings -> 'interest ^ ceiling * rate'. note -> 'text ^ text'. note -> 'hue ^ hue' } do: [ :each |
		self ask: session op: 'code.save' args: (self args: { 'class'. each key. 'side'. 'instance'. 'source'. each value. 'category'. 'accessing' }) ].
	kept := { account. savings. note. note } collect: [ :name | (Smalltalk at: name asSymbol) new ].
	(kept copyFrom: 1 to: 2) doWithIndex: [ :each :index | each instVarNamed: #ceiling put: index; instVarNamed: #owner put: 'Ada' ].
	(kept at: 3) instVarNamed: #size put: 7.
	(kept at: 2) instVarNamed: #rate put: 10.
	write := [ :name :old :fresh | files at: (path value: name) put: (self replace: old with: fresh in: (files textAt: (path value: name))) ].
	load := [ :more |
		| listed |
		listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
		more at: 'files' put: (listed collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]) asArray.
		self ask: session op: 'code.loadFromDisk' args: more ].
	taken := [ :more | | reply |
		reply := load value: more.
		self assert: (reply includesKey: 'result') description: (Json render: reply).
		reply at: 'result' ].
	files takeBases.
	write value: account value: '''ceiling''' value: '''limit'''.
	write value: account value: '^ ceiling * 2' value: '^ limit * 3'.
	write value: note value: '''size'', ' value: ''.
	error := self errorOf: (load value: Dictionary new).
	self assert: { 'refused'. 2 } equals: { error at: 'tag'. (error at: 'questions') size }.
	self assert: { account. note } equals: ((error at: 'questions') collect: [ :each | each at: 'class' ]) asArray.
	(error at: 'questions') do: [ :each |
		(each at: 'class') = account
			ifTrue: [
				self assert: { true. 2. 1 } equals: { (each at: 'changes') at: 'open'. ((each at: 'changes') at: 'removed') first at: 'objects'. ((each at: 'changes') at: 'users') size }.
				self assert: ((each at: 'text') includesSubstring: 'send this again with "renamed": {"', account, '": {"ceiling": "limit"}}, and its values stay') description: (each at: 'text').
				self assert: ((each at: 'text') includesSubstring: '"renamed": {"', account, '": {}} and "removed": {"', account, '": {"ceiling": 2}}') description: (each at: 'text') ]
			ifFalse: [
				self assert: ((each at: 'text') includesSubstring: '1 object has a value in `size`, which would be gone. Tell the user. If they may go, send this again with "removed": {"', note, '": {"size": 1}}') description: (each at: 'text') ] ].
	self assert: #(#owner #ceiling) asArray equals: ((Smalltalk at: account asSymbol) instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	error := self errorOf: (load value: (self args: { 'renamed'. self args: { 'Nobody'. Dictionary new } })).
	self assert: { 'badRequest'. true } equals: { error at: 'tag'. (error at: 'text') includesSubstring: 'Nobody' }.
	self assert: 'badRequest' equals: ((self errorOf: (load value: (self args: { 'removed'. self args: { note. #('size') } }))) at: 'tag').
	result := taken value: (self args: { 'check'. true. 'renamed'. self args: { account. self args: { 'ceiling'. 'limit' } }. 'removed'. self args: { note. self args: { 'size'. 1 } } }).
	self assert: { { account. '`ceiling` is called `limit`, and its values stay. The new name comes into ' , savings , '>>interest, and into its file'. true }. { note. '`size` goes, and the value that 1 object has in it is gone'. true } }
		equals: ((result at: 'plans') collect: [ :each | { each at: 'class'. each at: 'text'. each at: 'taken' } ]) asArray.
	self assert: 3 equals: (Smalltalk at: note asSymbol) instSize.
	result := taken value: (self args: { 'renamed'. self args: { account. self args: { 'ceiling'. 'limit' } }. 'removed'. self args: { note. self args: { 'size'. 1 } } }).
	self assert: #() asArray equals: (result at: 'refused').
	self assert: #('adopted' 'adopted') asArray equals: ((result at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self assert: { package, '/', savings, '.class.st' } equals: (result at: 'written').
	self assert: ((files textAt: (path value: savings)) includesSubstring: '^ limit * rate').
	self assert: ((result at: 'reports') anySatisfy: [ :each | (each at: 'class') = account and: [ (each at: 'text') beginsWith: '`ceiling` is called `limit` now in 2 objects' ] ]).
	self assert: { 1. 3. 20. 'Ada'. 2 } equals: { kept first instVarNamed: #limit. kept first fee. (kept at: 2) interest. (kept at: 2) instVarNamed: #owner. (Smalltalk at: note asSymbol) instSize }.
	self assert: 'disk' equals: (SystemChangeNotifier lastWriterOf: account asSymbol side: #instance selector: #fee).
	self deny: (SystemChangeNotifier lastWriterOf: savings asSymbol side: #instance selector: #interest) = 'disk'.
	self assert: #() asArray equals: (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files').
	"What nobody has a value in goes unasked, but not from under a method that the file leaves as it is."
	write value: note value: '''hue'', ' value: ''.
	result := taken value: Dictionary new.
	self assert: 1 equals: (result at: 'refused') size.
	self assert: note, '>>hue still uses `hue`. Correct it in its file too, and take both in together' equals: ((result at: 'refused') first at: 'text').
	self assert: 'remaining' equals: ((result at: 'files') first at: 'state').
	write value: note value: '^ hue' value: '^ 3'.
	result := taken value: Dictionary new.
	self assert: { #() asArray. '2 objects no longer have `hue`' } equals: { result at: 'refused'. (result at: 'reports') first at: 'text' }.
	self assert: { 1. 3 } equals: { (Smalltalk at: note asSymbol) instSize. (kept at: 3) hue }
]

{ #category : #tests }
ToolSessionTest >> testANewNameReachesEveryFileThatNeedsIt [
	"ADR-035 K.8, §28.3, D274: a file calls a variable something else, and a method of the class below uses it, whose file has a
	hand edit in another method. Taken in alone the first is refused conflict, naming the other, and nothing changes; for the new
	name couldn't be written there, and the files would build no image. Taken in together both files have it. Where the
	other one's edit can't be taken in, for it doesn't compile, the name is owed to the file, and written as soon as the file is
	taken in, or its edit undone."
	| files session package above below path edit load error var result |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	above := (self freshName: 'DiskNamed') asString.
	below := (self freshName: 'DiskNamedBelow') asString.
	path := [ :name | '/sources/', package, '/', name, '.class.st' ].
	edit := [ :name :old :new | files at: (path value: name) put: (self replace: old with: new in: (files textAt: (path value: name))) ].
	self define: (self header: above keys: ', #superclass : #IdentityObject, #instVars : [ ''first'' ], #category : ''', package, '''') in: package through: session.
	self define: (self header: below keys: ', #superclass : #', above, ', #category : ''', package, '''') in: package through: session.
	#( 'interest ^ first * 2' 'other ^ 1' ) do: [ :source |
		self ask: session op: 'code.save' args: (self args: { 'class'. below. 'side'. 'instance'. 'source'. source. 'category'. 'accessing' }) ].
	load := [ :names :renamed |
		| listed |
		listed := (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files') select: [ :file | names anySatisfy: [ :name | (file at: 'path') includesSubstring: name, '.class' ] ].
		self ask: session op: 'code.loadFromDisk' args: (self args: {
			'files'. (listed collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]) asArray.
			'renamed'. (renamed isNil ifTrue: [ Dictionary new ] ifFalse: [ self args: { above. self args: renamed } ]) }) ].
	files takeBases.
	edit value: above value: '''first''' value: '''second'''.
	edit value: below value: '^ 1' value: '^ 2'.
	error := self errorOf: (load value: { above } value: #('first' 'second')).
	self assert: { 'conflict'. { package, '/', below, '.class.st' } } equals: { error at: 'tag'. error at: 'files' }.
	self assert: 'a variable''s new name has to come into ', below, '>>interest as well, and ', package, '/', below, '.class.st has other changes on disk that are not taken in. Take that file in together with this. Nothing was taken in' equals: (error at: 'text').
	self assert: #(#first) asArray equals: ((Smalltalk at: above asSymbol) instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	result := (load value: { above. below } value: #('first' 'second')) at: 'result'.
	self assert: #('adopted' 'adopted') asArray equals: ((result at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self assert: { true. true } equals: { (files textAt: (path value: below)) includesSubstring: '^ second * 2'. (files textAt: (path value: below)) includesSubstring: '^ 2' }.
	"An edit that doesn't compile keeps its file out; the name comes into it with the next one."
	edit value: above value: '''second''' value: '''third'''.
	edit value: below value: '^ 2' value: '^ nowhere'.
	result := (load value: { above. below } value: #('second' 'third')) at: 'result'.
	self assert: #('adopted' 'remaining') asArray equals: ((result at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self assert: 1 equals: (result at: 'warnings') size.
	self assert: ((files textAt: (path value: below)) includesSubstring: '^ second * 2').
	edit value: below value: '^ nowhere' value: '^ 3'.
	result := (load value: { below } value: nil) at: 'result'.
	self assert: { { package, '/', below, '.class.st' }. true } equals: { result at: 'written'. (files textAt: (path value: below)) includesSubstring: '^ third * 2' }.
	self assert: 3 equals: (Smalltalk at: below asSymbol) new other.
	"And where the edit is undone."
	edit value: above value: '''third''' value: '''fourth'''.
	edit value: below value: '^ 3' value: '^ nowhere'.
	load value: { above. below } value: #('third' 'fourth').
	edit value: below value: '^ nowhere' value: '^ 3'.
	self assert: #() asArray equals: (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files').
	self assert: ((files textAt: (path value: below)) includesSubstring: '^ fourth * 2')
]

{ #category : #tests }
ToolSessionTest >> testTwoClassesRenameAndAMethodUsesBothNames [
	"ADR-035 K.8, §28.3, D274: the files call a variable of a class and one of the class below something else, and a method of the one
	below uses both new names. Neither header can be taken in with the files' version of it alone; the load takes both in all the same,
	whichever file comes first. Every object keeps its values, and the files stay as they are."
	#(true false) do: [ :aboveFirst |
		| files session package above below path edit object listed result texts |
		files := RecordingFiles new.
		session := ToolSession on: connection.
		session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
		package := self scratchPackageIn: session.
		above := (self freshName: (aboveFirst ifTrue: [ 'DiskATwo' ] ifFalse: [ 'DiskZTwo' ])) asString.
		below := (self freshName: 'DiskMTwo') asString.
		path := [ :name | '/sources/', package, '/', name, '.class.st' ].
		edit := [ :name :old :new | files at: (path value: name) put: (self replace: old with: new in: (files textAt: (path value: name))) ].
		self define: (self header: above keys: ', #superclass : #IdentityObject, #instVars : [ ''one'' ], #category : ''', package, '''') in: package through: session.
		self define: (self header: below keys: ', #superclass : #', above, ', #instVars : [ ''two'' ], #category : ''', package, '''') in: package through: session.
		#( 'both ^ one + two' 'first ^ one' ) do: [ :source |
			self ask: session op: 'code.save' args: (self args: { 'class'. below. 'side'. 'instance'. 'source'. source. 'category'. 'accessing' }) ].
		object := (Smalltalk at: below asSymbol) new instVarNamed: #one put: 3; instVarNamed: #two put: 4; yourself.
		files takeBases.
		edit value: above value: '''one''' value: '''uno'''.
		edit value: below value: '''two''' value: '''due'''.
		edit value: below value: '^ one + two' value: '^ uno * due'.
		edit value: below value: '^ one' value: '^ uno'.
		texts := { files textAt: (path value: above). files textAt: (path value: below) }.
		listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
		result := (self ask: session op: 'code.loadFromDisk' args: (self args: {
			'files'. (listed collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]) asArray.
			'renamed'. (self args: { above. self args: #('one' 'uno'). below. self args: #('two' 'due') }) })) at: 'result'.
		self assert: #() asArray equals: (result at: 'refused').
		self assert: #('adopted' 'adopted') asArray equals: ((result at: 'files') collect: [ :each | each at: 'state' ]) asArray.
		self assert: { 12. 3. 3. 4 } equals: { object both. object first. object instVarNamed: #uno. object instVarNamed: #due }.
		self assert: texts equals: { files textAt: (path value: above). files textAt: (path value: below) }.
		self assert: #() asArray equals: (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files') ]
]

{ #category : #tests }
ToolSessionTest >> testAVariableMovesToTheClassAboveOnDisk [
	"ADR-035 K.8, §28.3: two class files of one load of which the class above gets the variable that the one below leaves out. The
	first, in the order of the files, clashes with the class below as it still is, and is taken in once the other one is. The values
	of the one below are asked about: they don't move along. The method of the files that comes along isn't saved a second time."
	| files session package above below path edit kept listed request error result seq |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	above := (self freshName: 'DiskAbove') asString.
	below := (self freshName: 'DiskBelow') asString.
	path := [ :name | '/sources/', package, '/', name, '.class.st' ].
	edit := [ :name :old :new | files at: (path value: name) put: (self replace: old with: new in: (files textAt: (path value: name))) ].
	self define: (self header: above keys: ', #superclass : #IdentityObject, #instVars : [ ''owner'' ], #category : ''', package, '''') in: package through: session.
	self define: (self header: below keys: ', #superclass : #', above, ', #instVars : [ ''note'', ''rate'' ], #category : ''', package, '''') in: package through: session.
	self ask: session op: 'code.save' args: (self args: { 'class'. below. 'side'. 'instance'. 'source'. 'note ^ note'. 'category'. 'accessing' }).
	kept := (Smalltalk at: below asSymbol) new instVarNamed: #note put: 4; instVarNamed: #rate put: 5; yourself.
	files takeBases.
	edit value: above value: '''owner''' value: '''owner'', ''note'''.
	edit value: below value: '''note'', ' value: ''.
	edit value: below value: '^ note' value: '^ rate'.
	listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
	request := self args: { 'files'. (listed collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]) asArray }.
	error := self errorOf: (self ask: session op: 'code.loadFromDisk' args: request).
	self assert: { below } equals: ((error at: 'questions') collect: [ :each | each at: 'class' ]) asArray.
	request at: 'removed' put: (self args: { below. self args: { 'note'. 1 } }).
	seq := SystemChangeNotifier latestSeq.
	result := (self ask: session op: 'code.loadFromDisk' args: request) at: 'result'.
	self assert: #() asArray equals: (result at: 'refused').
	self assert: #('adopted' 'adopted') asArray equals: ((result at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self assert: { nil. 5. 3 } equals: { kept instVarNamed: #note. kept note. kept class instSize }.
	self assert: { above. below } equals: ((result at: 'reports') collect: [ :each | each at: 'class' ]) asArray sorted.
	"One record of the class below, which has the method; none of the method by itself."
	self assert: { { #classChanged. { #note } } } equals: ((((SystemChangeNotifier changesSince: seq) at: 2) select: [ :each | each className = below asSymbol ])
		collect: [ :each | { each kind. (each methodsAlong collect: [ :method | method at: 3 ]) asArray } ]) asArray
]

{ #category : #tests }
ToolSessionTest >> testPackageStsOfOneLoadAreTakenInWhateverTheirOrder [
	"The review of slice WS-K45 (1): two package.st files taken in by one code.loadFromDisk whose requirements turn round — on disk A requires B and B no longer requires A, where the image has B requiring A — are both taken in: A's, first in path order, meets a cycle with the registry of its moment and is tried again once B's is in. And a package.st with a class file of its package in one load: both taken in, the record and the class's header."
	| files session a b klass var header var listed var loaded |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	a := (self freshName: 'K45PairA') asString.
	b := (self freshName: 'K45PairB') asString.
	klass := (self freshName: 'K45PairClass') asString.
	[ self ask: session op: 'code.definePackage' args: (self args: { 'name'. a. 'requires'. #('Kernel-Objects'). 'comment'. 'A of the pair.' }).
	self ask: session op: 'code.definePackage' args: (self args: { 'name'. b. 'requires'. { 'Kernel-Objects'. a }. 'comment'. 'B of the pair.' }).
	header := self header: klass keys: ', #superclass : #IdentityObject, #category : ''', b, ''''.
	self define: header in: b through: session.
	files takeBases.
	files at: '/sources/', a, '/package.st' put: '"A of the pair, now requiring B."
Package { #name : #''', a, ''', #requires : [ #''Kernel-Objects'', #''', b, ''' ] }'.
	files at: '/sources/', b, '/package.st' put: '"B of the pair, requiring A no more."
Package { #name : #''', b, ''', #requires : [ #''Kernel-Objects'' ] }'.
	listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
	self assert: 2 equals: listed size.
	self assert: a, '/package.st' equals: ((listed at: 1) at: 'path').
	loaded := (self ask: session op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: (listed collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]) asArray; yourself)) at: 'result'.
	self assert: #() asArray equals: (loaded at: 'refused').
	self assert: #('adopted' 'adopted') asArray equals: ((loaded at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self assert: { #'Kernel-Objects'. b asSymbol } equals: (PackageManager packageNamed: a asSymbol) requires asArray.
	self assert: #(#'Kernel-Objects') asArray equals: (PackageManager packageNamed: b asSymbol) requires asArray.
	"A package.st and a class file of its package in one load."
	files takeBases.
	files at: '/sources/', b, '/package.st' put: '"B, edited beside its class."
Package { #name : #''', b, ''', #requires : [ #''Kernel-Objects'' ] }'.
	files at: '/sources/', b, '/', klass, '.class.st' put: (self replace: 'Defined by ToolSessionTest.' with: 'Edited on disk beside its package.' in: (files textAt: '/sources/', b, '/', klass, '.class.st')).
	listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
	self assert: 2 equals: listed size.
	loaded := (self ask: session op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: (listed collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]) asArray; yourself)) at: 'result'.
	self assert: #() asArray equals: (loaded at: 'refused').
	self assert: #('adopted' 'adopted') asArray equals: ((loaded at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self assert: 'B, edited beside its class.' equals: (PackageManager packageNamed: b asSymbol) comment.
	self assert: 'Edited on disk beside its package.' equals: (Behavior commentOf: (Smalltalk at: klass asSymbol)) ]
		ensure: [
			PackageManager apply: (ClassRemoval className: klass) ifRefused: [ :each | each ].
			PackageManager apply: (PackageRemoval name: a asSymbol) ifRefused: [ :each | each ].
			PackageManager apply: (PackageRemoval name: b asSymbol) ifRefused: [ :each | each ].
			PackageManager apply: (PackageRemoval name: a asSymbol) ifRefused: [ :each | each ] ]
]

{ #category : #tests }
ToolSessionTest >> testALoadNamesAFileBackAtItsBaseReturned [
	"The review of slice WS-K45b (2): code.loadFromDisk answers returned for a file back at its base on its own since the caller saw it differ, and inSync for one that never differed — the two apart."
	| files path |
	files := RecordingFiles new.
	path := '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	[ | session original listed loaded |
	self install: 'toolBack
	^ #image' in: ToolSessionEditFixture.
	files at: path put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	files at: '/sources/Web-Tools/ToolSessionValueFixture.class.st' put: ((ToolSession on: nil) tonelOfClass: ToolSessionValueFixture).
	files takeBases.
	original := files textAt: path.
	files at: path put: (self replace: '^ #image' with: '^ #disk' in: original).
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
	self assert: 1 equals: listed size.
	files at: path put: original.
	loaded := (self ask: session op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: {
		Dictionary new at: 'path' put: ((listed at: 1) at: 'path'); at: 'hash' put: ((listed at: 1) at: 'hash'); yourself.
		Dictionary new at: 'path' put: 'Web-Tools/ToolSessionValueFixture.class.st'; at: 'hash' put: nil; yourself }; yourself)) at: 'result'.
	self assert: #('returned' 'inSync') asArray equals: ((loaded at: 'files') collect: [ :each | each at: 'state' ]) asArray ]
		ensure: [ self removeSelector: #toolBack from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testAReadOnlyProcessRefusesEveryCodeChangeAndSaysSo [
	"ADR-035 K6 (b) (slice WS-MV5): where another process writes the project, every code change is refused readOnly before any effect, naming that process, and session.attached says it."
	| files session error |
	files := RecordingFiles new.
	files takeBases.
	files readOnly: 'process 7 (manytalk mcp, over stdio)'.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	self assert: 'process 7 (manytalk mcp, over stdio)' equals: session readOnlyWord.
	connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolNever ^ 1' category: 'checks' epoch: nil).
	connection queue: (self request: 2 op: 'code.definePackage' args: (Dictionary new at: 'name' put: 'Tool-Never'; yourself)).
	session step; step.
	error := self errorOf: (connection sentObjects at: 1).
	self assert: 'readOnly' equals: (error at: 'tag').
	self assert: ((error at: 'text') includesSubstring: 'process 7').
	self assert: 'readOnly' equals: ((self errorOf: (connection sentObjects at: 2)) at: 'tag').
	self deny: (ToolSessionEditFixture includesSelector: #toolNever).
	self assert: (PackageManager packageNamed: #'Tool-Never') isNil
]

{ #category : #tests }
ToolSessionTest >> testATabLearnsOfATakeOverAndItsSavesAreWrittenThen [
	"ADR-035 K.7 (slice WS-MV10): a tab attached to a read-only process is told when the floor changes — session.floor { readOnly, before } once, after its pump's poll —, a new writer named first, then this process writing once it took writing over; then its save is written."
	| files writer session pushes var floor var reply |
	files := RecordingFiles new.
	files at: '/sources/Web-Tools/ToolSessionEditFixture.class.st' put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	files takeBases.
	files readOnly: 'process 7 (manytalk mcp, over stdio)'.
	writer := SourcesWriterBeside on: '/sources' files: files.
	session := ToolSession on: connection.
	session sourcesWriter: writer.
	"The pump sends the writer its poll first (pollDiskIfDue, one-way to an actor; here the writer object polls). A tab is told the floor at its attach (session.attached's readOnly); this session, which never attached, is told it by its first push."
	writer poll.
	self assert: true equals: session pushFloorIfChanged.
	self assert: false equals: session pushFloorIfChanged.
	files readOnly: 'process 8 (manytalk serve on port 8799)'.
	writer poll.
	self assert: true equals: session pushFloorIfChanged.
	writer poll.
	self assert: false equals: session pushFloorIfChanged.
	files takeOver: false.
	writer poll.
	self assert: true equals: session pushFloorIfChanged.
	pushes := connection sentObjects select: [ :each | (each at: 'event' ifAbsent: [ nil ]) = 'session.floor' ].
	self assert: 3 equals: pushes size.
	self assert: 'process 7 (manytalk mcp, over stdio)' equals: (((pushes at: 1) at: 'data') at: 'readOnly').
	floor := (pushes at: 2) at: 'data'.
	self assert: 'process 8 (manytalk serve on port 8799)' equals: (floor at: 'readOnly').
	self assert: 'process 7 (manytalk mcp, over stdio)' equals: (floor at: 'before').
	floor := (pushes at: 3) at: 'data'.
	self assert: nil equals: (floor at: 'readOnly').
	self assert: 'process 8 (manytalk serve on port 8799)' equals: (floor at: 'before').
	[ connection queue: (self saveRequest: 1 class: 'ToolSessionEditFixture' side: 'instance' source: 'toolTakenOver ^ 1' category: 'checks' epoch: nil).
	session step.
	reply := (connection sentObjects detect: [ :each | (each at: 'id' ifAbsent: [ nil ]) = 1 ]) at: 'result'.
	self assert: #('Web-Tools/ToolSessionEditFixture.class.st') asArray equals: (reply at: 'written').
	self assert: ((files textAt: '/sources/Web-Tools/ToolSessionEditFixture.class.st') includesSubstring: 'toolTakenOver') ]
		ensure: [ self removeSelector: #toolTakenOver from: ToolSessionEditFixture ]
]

{ #category : #tests }
ToolSessionTest >> testAClassFileMovedToAnotherPackageDirectoryIsOneChange [
	"The review of slice WS-MV5, m2: a class's file moved to another package directory (git mv) and taken in with code.loadFromDisk keeps the class and its methods — the file it left is no removal of them —, and the file it left is taken in as gone."
	| files from to session reply |
	files := RecordingFiles new.
	from := '/sources/Web-Tools/ToolSessionEditFixture.class.st'.
	to := '/sources/Web-Moved/ToolSessionEditFixture.class.st'.
	files at: from put: ((ToolSession on: nil) tonelOfClass: ToolSessionEditFixture).
	files takeBases.
	files at: to put: (files textAt: from).
	files remove: from.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	connection queue: (self request: 1 op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: { Dictionary new at: 'path' put: 'Web-Tools/ToolSessionEditFixture.class.st'; at: 'hash' put: nil; yourself }; yourself)).
	session step.
	reply := (connection sentObjects at: 1) at: 'result'.
	self assert: 'adopted' equals: (((reply at: 'files') at: 1) at: 'state').
	self assert: (Smalltalk at: #ToolSessionEditFixture ifAbsent: [ nil ]) notNil.
	self assert: #original equals: ToolSessionEditFixture new original.
	self assert: #classOriginal equals: ToolSessionEditFixture classOriginal
]

{ #category : #'tests - low space' }
ToolSessionTest >> testThePumpPushesEachLowSpaceChangeOnceAndAttachTellsAStateNotNormal [
	"ADR-032 E.11.10 (slice WS-LS4; the administrator's decision D200), from a stubbed reading: a tab's pump pushes system.lowSpace once per change of the heap's level — nothing while the count is unmoved —, and session.attached carries the present state when it is not normal (nil when it is)."
	| session reading |
	connection keepOpen.
	session := self durableSessionOn: connection.
	reading := [ :state :changes |
		Dictionary new
			at: 'changes' put: changes;
			at: 'reading' put: (Dictionary new at: 'state' put: state; at: 'episodes' put: 1; at: 'criticals' put: 0; at: 'liveWords' put: 820; at: 'boundWords' put: 1000; at: 'lowestRoomWords' put: 180; yourself);
			yourself ].
	[ session stubLowSpace: (reading value: 'normal' value: 0).
	session announce: false.
	self assert: nil equals: ((self events: 'session.attached' on: connection) first at: 'lowSpace').
	session pump.
	self assert: 0 equals: (self events: 'system.lowSpace' on: connection) size.
	session stubLowSpace: (reading value: 'low' value: 1).
	session pump.
	session pump.
	self assert: #('low') asArray equals: ((self events: 'system.lowSpace' on: connection) collect: [ :each | each at: 'state' ]).
	self assert: 820 equals: ((self events: 'system.lowSpace' on: connection) first at: 'liveWords').
	session stubLowSpace: (reading value: 'normal' value: 2).
	session pump.
	self assert: #('low' 'normal') asArray equals: ((self events: 'system.lowSpace' on: connection) collect: [ :each | each at: 'state' ]).
	session stubLowSpace: (reading value: 'critical' value: 3).
	session announce: true.
	self assert: 'critical' equals: (((self events: 'session.attached' on: connection) last at: 'lowSpace') at: 'state').
	session pump.
	self assert: 2 equals: (self events: 'system.lowSpace' on: connection) size ]
		ensure: [ session finish ]
]

{ #category : #tests }
ToolSessionTest >> testInspectsAStandInWithoutItsHome [
	"A stand-in of a remote object is shown as what it is here, a protocol object with its OID and its timeline, and its home is asked for nothing (ADR-T01 D.3): the class of this one has no route, so any message forwarded would signal RemoteRouteMissing."
	| session object fields var elements var ref |
	session := ToolSession on: connection.
	ref := (self evaluate: 'RemoteStandIn for: RemoteStandInUnroutedFixture oid: (ByteArray new: 16) timeline: 5' in: session) at: 'object'.
	object := (self ask: session op: 'inspect.object' ref: ref) at: 'result'.
	self assert: { 'RemoteStandInUnroutedFixture'. 'protocol'. false } equals: { object at: 'className'. object at: 'kind'. object at: 'isValue' }.
	fields := (self ask: session op: 'inspect.fields' ref: ref) at: 'result'.
	self assert: #('oid' 'timeline') asArray equals: (fields collect: [ :each | each at: 'name' ]).
	self assert: '5' equals: (fields last at: 'printString').
	elements := (self ask: session op: 'inspect.elements' ref: ref) at: 'result'.
	self assert: 0 equals: (elements at: 'size').
	self assert: 'refused' equals: (((self ask: session op: 'inspect.id' ref: ref) at: 'error') at: 'tag').
	ref := (self evaluate: 'Array with: (RemoteStandIn for: RemoteStandInUnroutedFixture oid: (ByteArray new: 16) timeline: 5)' in: session) at: 'object'.
	elements := (self ask: session op: 'inspect.elements' ref: ref) at: 'result'.
	self assert: ((elements at: 'elements') first at: 'readable')
]

{ #category : #tests }
ToolSessionTest >> testAnErrorWhoseTextIsNoStringSaysSo [
	"Error signal: 3: the signaller's mistake is named, and not one of messageText."
	| session textOf |
	session := ToolSession on: nil.
	textOf := [ :block | block on: Error do: [ :error | error return: (session failureText: error) ] ].
	self assert: 'Error: its text is a SmallInteger, not a String' equals: (textOf value: [ Error signal: 3 ]).
	self assert: 'Error: its text is an Array, not a String' equals: (textOf value: [ Error new messageText: (Array new: 1); signal ]).
	self assert: 'Error: three' equals: (textOf value: [ Error signal: 'three' ]).
	self assert: 'Error: three' equals: (textOf value: [ Error signal: #three ]).
	self assert: 'MessageNotUnderstood: + takes a number, not a String' equals: (textOf value: [ 3 + 'a' ])
]

{ #category : #'tests - disk' }
ToolSessionTest >> testAMethodOnDiskInACategoryOfAnotherPackageIsNotTakenIn [
	"code.loadFromDisk has the builder's rule: in an extension file of Web-Server a method names Web-Server. It stays out with the builder's sentence, and with the right category it is taken in."
	| files path take var reply |
	files := RecordingFiles new.
	path := '/sources/Web-Server/ToolSessionEditFixture.extension.st'.
	files at: path put: 'Extension { #name : #ToolSessionEditFixture }
'.
	files takeBases.
	take := [ :category | | session listed |
		files at: path put: 'Extension { #name : #ToolSessionEditFixture }

{ #category : #''' , category , ''' }
ToolSessionEditFixture >> toolOnDisk [
	^ #disk
]
'.
		session := ToolSession on: connection.
		session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
		listed := ((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files'.
		(self ask: session op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: (listed collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]); yourself)) at: 'result' ].
	[ #('accessing' '*Web-Tools-more' '*web-server') do: [ :each |
		reply := take value: each.
		self assert: 1 equals: (reply at: 'refused') size.
		self assert: ((Json render: (reply at: 'refused')) includesSubstring: 'ToolSessionEditFixture >> toolOnDisk: Web-Server adds this method to a class of Web-Tools, so its category has to name Web-Server').
		self deny: (ToolSessionEditFixture includesSelector: #toolOnDisk) ].
	reply := take value: '*Web-Server-more'.
	self assert: #() asArray equals: (reply at: 'refused').
	self assert: #disk equals: ToolSessionEditFixture new toolOnDisk ]
		ensure: [ self removeSelector: #toolOnDisk from: ToolSessionEditFixture ]
]

{ #category : #'tests - project' }
ToolSessionTest >> testUnderAProjectAMethodThatComesWithAClassIsNeverUnderTheKernelsStar [
	"Of the class's own method: its category would name a package of the kernel, whose files a project never writes."
	| files session name var error var reply |
	files := RecordingFiles new.
	session := self projectSessionOver: files.
	name := 'ToolCategory', (Array new: 1) identityHash printString.
	[ | define |
	define := [ :category | self ask: session op: 'code.defineClass' args: (self args: {
		'package'. 'Web-Tools'. 'definition'. 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''Web-Tools'' }'.
		'methods'. { self args: { 'side'. 'instance'. 'source'. 'lost ^ 1'. 'category'. category }. self args: { 'side'. 'class'. 'source'. 'kept ^ 1'. 'category'. 'checks' } } }) ].
	error := self assertRefusedKernel: (define value: '*Kernel-Objects-x').
	self assert: name, ' >> lost in `*Kernel-Objects-x`: a category with the star of a package of the kernel, whose files a project never writes, so that the method would be in no file. Write a protocol without a star, or the star of a package of yours (*Web-Tools)' equals: (error at: 'text').
	self assert: 'refused' equals: ((self errorOf: (define value: '*Nowhere')) at: 'tag').
	self deny: (Smalltalk includesKey: name asSymbol).
	self assert: #() asArray equals: files writes.
	reply := (define value: '*Web-Tools-x') at: 'result'.
	self assert: #() asArray equals: (reply at: 'warnings' ifAbsent: [ #() ]) asArray.
	self assert: #('class' 'extension') asArray equals: ((reply at: 'written') collect: [ :path | (path endsWith: '.class.st') ifTrue: [ 'class' ] ifFalse: [ 'extension' ] ]) asArray sorted ]
		ensure: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :each | nil ] ]
]

{ #category : #'tests - disk' }
ToolSessionTest >> testTheCheckOfFilesSaysWhatWouldNotComeIn [
	"code.loadFromDisk with check changes nothing and names every target that it would refuse, in the words that it has then: a wrong category, a method that does not compile, and one of a class that is not there."
	| files session target var check load listed var refused |
	files := RecordingFiles new.
	target := '/sources/Web-Server/ToolSessionEditFixture.extension.st'.
	files at: target put: 'Extension { #name : #ToolSessionEditFixture }
'.
	files at: '/sources/Web-Server/ToolNobody.extension.st' put: 'Extension { #name : #ToolNobody }
'.
	files takeBases.
	files at: '/sources/Web-Server/ToolNobody.extension.st' put: 'Extension { #name : #ToolNobody }

{ #category : #''*Web-Server'' }
ToolNobody >> nobody [
	^ 1
]
'.
	files at: target put: 'Extension { #name : #ToolSessionEditFixture }

{ #category : #accessing }
ToolSessionEditFixture class >> toolPlain [
	^ 1
]

{ #category : #''*Web-Server'' }
ToolSessionEditFixture >> toolRight [
	^ 1
]

{ #category : #''*Web-Server'' }
ToolSessionEditFixture >> toolWrong [
	^ noSuchVariable
]
'.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	listed := (((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files') collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ].
	load := [ :check0 | (self ask: session op: 'code.loadFromDisk' args: (self args: { 'files'. listed. 'check'. check0 })) at: 'result' ].
	[ check := (load value: true) at: 'refused'.
	self assert: #('ToolNobody >> nobody' 'ToolSessionEditFixture >> toolWrong' 'ToolSessionEditFixture class >> toolPlain') asArray equals: (check collect: [ :each | each at: 'target' ]) asArray sorted.
	self deny: (ToolSessionEditFixture includesSelector: #toolRight).
	refused := (load value: false) at: 'refused'.
	self assert: (check collect: [ :each | each at: 'target' ]) asArray sorted equals: (refused collect: [ :each | each at: 'target' ]) asArray sorted.
	self assert: (((refused detect: [ :each | (each at: 'target') endsWith: 'toolPlain' ]) at: 'text') beginsWith: 'ToolSessionEditFixture class >> toolPlain: Web-Server adds this method to a class of Web-Tools').
	self assert: ((refused detect: [ :each | (each at: 'target') endsWith: 'toolPlain' ]) at: 'text') equals: ((check detect: [ :each | (each at: 'target') endsWith: 'toolPlain' ]) at: 'text').
	self assert: (ToolSessionEditFixture includesSelector: #toolRight) ]
		ensure: [ self removeSelector: #toolRight from: ToolSessionEditFixture ]
]

{ #category : #'tests - disk' }
ToolSessionTest >> testAFoldersPackageIsTheOneItsRecordNames [
	"The builder goes by package.st, whatever its folder is called, and so does taking a file in."
	| files session listed var reply |
	files := RecordingFiles new.
	files at: '/sources/Folder/package.st' put: '"A folder of another name."
Package { #name : #''Web-Server'' }
'.
	files at: '/sources/Folder/ToolSessionEditFixture.extension.st' put: 'Extension { #name : #ToolSessionEditFixture }
'.
	files takeBases.
	files at: '/sources/Folder/ToolSessionEditFixture.extension.st' put: 'Extension { #name : #ToolSessionEditFixture }

{ #category : #''*Web-Server-x'' }
ToolSessionEditFixture >> toolRight [
	^ 1
]
'.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	listed := ((((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files') collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]) select: [ :file | (file at: 'path') endsWith: '.extension.st' ].
	[ reply := (self ask: session op: 'code.loadFromDisk' args: (self args: { 'files'. listed })) at: 'result'.
	self assert: #() asArray equals: (reply at: 'refused').
	self assert: (ToolSessionEditFixture includesSelector: #toolRight) ]
		ensure: [ self removeSelector: #toolRight from: ToolSessionEditFixture ]
]

{ #category : #'tests - disk' }
ToolSessionTest >> testAMethodThatComesWithAHeaderOnDiskHasToNameItsPackage [
	"A header that leaves a variable out takes the files' versions of the methods that used it along. One of them in an extension file without the star would pass for the class's own, so the header stays out with it, before anything is taken in."
	| files session package name other path extension var load var result |
	files := RecordingFiles new.
	session := ToolSession on: connection.
	session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
	package := self scratchPackageIn: session.
	name := 'ToolAlong', (Array new: 1) identityHash printString.
	other := 'Web-Server'.
	path := '/sources/', package, '/', name, '.class.st'.
	extension := '/sources/', other, '/', name, '.extension.st'.
	[ self deny: ((self ask: session op: 'code.defineClass' args: (self args: { 'package'. package. 'definition'. 'Class { #name : #', name, ', #superclass : #IdentityObject, #instVars : [ ''a'', ''b'' ], #category : ''', package, ''' }' })) includesKey: 'error').
	self deny: ((self ask: session op: 'code.save' args: (self args: { 'class'. name. 'side'. 'instance'. 'source'. 'sum ^ a'. 'category'. '*', other })) includesKey: 'error').
	files takeBases.
	files at: path put: (self replace: '''a'', ''b''' with: '''b''' in: (files textAt: path)).
	load := [ :category :check |
		files at: extension put: 'Extension { #name : #', name, ' }

{ #category : #', category, ' }
', name, ' >> sum [
	^ b
]
'.
		(self ask: session op: 'code.loadFromDisk' args: (self args: {
			'files'. ((((self ask: session op: 'code.diskChanges' args: Dictionary new) at: 'result') at: 'files') collect: [ :file | Dictionary new at: 'path' put: (file at: 'path'); at: 'hash' put: (file at: 'hash'); yourself ]).
			'check'. check })) at: 'result' ].
	result := load value: 'accessing' value: true.
	self assert: { false } equals: ((result at: 'plans') collect: [ :each | each at: 'taken' ]) asArray.
	self assert: ((((result at: 'plans') at: 1) at: 'text') includesSubstring: name, ' >> sum: Web-Server adds this method to a class of ', package).
	result := load value: 'accessing' value: false.
	self assert: 2 equals: (result at: 'refused') size.
	self assert: 2 equals: (Smalltalk at: name asSymbol) instSize.
	result := load value: '''*Web-Server''' value: false.
	self assert: #() asArray equals: (result at: 'refused').
	self assert: { 1. #'*Web-Server' } equals: { (Smalltalk at: name asSymbol) instSize. ((Smalltalk at: name asSymbol) >> #sum) category } ]
		ensure: [
			PackageManager apply: (ClassRemoval className: name) ifRefused: [ :each | nil ].
			PackageManager apply: (PackageRemoval name: package asSymbol) ifRefused: [ :each | nil ] ]
]

{ #category : #'tests - code' }
ToolSessionTest >> testAPageReadsItsOwnClassesAlone [
	"code.classes with from and limit makes no entry of a class beyond its page, and code.export with atMost ends where it passes that: an export of 5,000 classes took 19 s before it was refused."
	| counting answer var page whole |
	counting := ToolSessionCountingFixture on: connection.
	answer := [ :operation :pairs |
		counting forget.
		self ask: counting op: operation args: (self args: pairs) ].
	whole := (answer value: 'code.classes' value: { 'package'. 'Web-Tools' }) at: 'result'.
	self assert: whole size > 10.
	self assert: whole size equals: counting read size + counting rows.
	page := (answer value: 'code.classes' value: { 'package'. 'Web-Tools'. 'from'. 4. 'limit'. 3 }) at: 'result'.
	self assert: 3 equals: counting read size + counting rows.
	self assert: whole size equals: (page at: 'total').
	self assert: ((whole copyFrom: 4 to: 6) collect: [ :each | each at: 'name' ]) equals: ((page at: 'classes') collect: [ :each | each at: 'name' ]).
	page := (answer value: 'code.export' value: { 'package'. 'Web-Tools'. 'atMost'. 10 }) at: 'error'.
	self assert: 'tooLong' equals: (page at: 'tag').
	self assert: 'Web-Tools/', ((whole detect: [ :each | (each at: 'retired') not ]) at: 'name'), '.class.st' equals: (page at: 'path').
	self assert: 1 equals: counting rendered
]

{ #category : #'tests - files changed on disk' }
ToolSessionTest >> testAClassGoesWithItsMethodsOrStaysWhole [
	"Two classes whose files are gone, one inheriting from the other: the subclass goes first, whatever their files' order, and one load takes both in. One whose subclass is still in its file stays, and with it its methods: they went, and left it empty."
	| files load classes var reply |
	files := RecordingFiles new.
	classes := #('GoesAbove' 'GoesBelow').
	load := [ :names | | session |
		session := ToolSession on: connection.
		session sourcesWriter: (SourcesWriterBeside on: '/sources' files: files).
		connection queue: (self request: 1 op: 'code.loadFromDisk' args: (Dictionary new at: 'files' put: (names collect: [ :each | Dictionary new at: 'path' put: 'Web-Tools/', each, '.class.st'; at: 'hash' put: nil; yourself ]) asArray; yourself)).
		session step.
		connection sentObjects last at: 'result' ].
	[ #('IdentityObject' 'GoesAbove') with: classes do: [ :superclass :name |
		PackageManager apply: (ClassSave package: #'Web-Tools' definition: 'Class { #name : #', name, ', #superclass : #', superclass, ', #category : ''Web-Tools'' }' comment: nil newVersion: false methods: { { #instance. 'answer ^ 1'. #probe } }) ifRefused: [ :refusal | self fail: refusal text ].
		files at: '/sources/Web-Tools/', name, '.class.st' put: ((ToolSession on: nil) tonelOfClass: (Smalltalk at: name asSymbol)) ].
	files takeBases.
	files remove: '/sources/Web-Tools/GoesAbove.class.st'.
	reply := load value: #('GoesAbove').
	self assert: 1 equals: (reply at: 'refused') size.
	self assert: (((reply at: 'refused') first at: 'text') includesSubstring: 'has subclasses (GoesBelow)') description: ((reply at: 'refused') first at: 'text').
	self assert: 1 equals: (Smalltalk at: #GoesAbove) new answer.
	files remove: '/sources/Web-Tools/GoesBelow.class.st'.
	reply := load value: classes.
	self assert: #() asArray equals: (reply at: 'refused').
	self assert: #('adopted' 'adopted') asArray equals: ((reply at: 'files') collect: [ :each | each at: 'state' ]) asArray.
	self deny: (classes anySatisfy: [ :each | Smalltalk includesKey: each asSymbol ]) ]
		ensure: [ #('GoesBelow' 'GoesAbove') do: [ :name | PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :refusal | nil ] ] ]
]
