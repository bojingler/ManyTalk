"I am the system change notifier (ADR-014 §5; ADR-017 J): on my class side the façade and the sealed reference of the service actor, on my instance side its behaviour. The code-modification methods — Behavior >> addSelector:withMethod: and removeSelector:, ValueClass named:fields:..., SystemDictionary >> at:put: — hand me an immutable SystemChange after their primitive succeeded (notify:, a one-way #changed: message), and each of my turns offers it to my subscribers (ServiceSubscribers): actor references receive systemChanged: aSystemChange, SharedQueues receive the change while they have room — I never wait for a subscriber. Changes are offered in acceptance order (§15.3), so the changes one process makes arrive in the order it made them, with increasing epochs.

subscribeCountingGaps: (since slice WS-MC1a; ADR-035 J.9) subscribes a SharedQueue that counts what it misses: a change it has no room for is not lost silently, since an Integer gap mark — how many it missed — is put on it in their place as soon as it has room, at the next change or at the next flush (ServiceSubscribers >> addCounting:). subscribe: and unsubscribe: (an ActorReference or the SharedReference of a SharedQueue) are one-way messages, ordered with the subscriber's own modifications; flush is a request that answers — the number of changes published so far — once every message accepted before it has been handled, so a test notifies, flushes, and reads its queue. My class-side initialize spawns the service in the boot phase with a bounded mailbox that admits by waiting (Companion §3.2); nothing is notified before it exists (the early boot phase, a pre-boot image) or from its own turns. The image carries it idle (ADR-017 H). The web class browser of M7 is the first planned subscriber (ADR-014 §5).

Since slice WS-MV1 (ADR-035 K.2, K.3; the administrator's decision D140) I am the image's one ordered stream of code changes and the dependency registry:
- seq: I number what I publish — my published count, in acceptance order (§15.3) — and hand subscribers and dependents a copy of each record carrying its seq and its package (SystemChange >> published:package:; an extension method's package from its category, CodeRegistry >> packageOfChange:). The record's origin, writer and package say who made it and what it concerns.
- The ring: I keep the latest ringCapacity records (1 024) for replay. changesSince: aSeq answers { latest seq. the records after aSeq } — or { latest. nil. how many were missed } when aSeq is older than the ring —, and subscribeCountingGaps:since: subscribes a counting queue and replays onto it in one turn, the missed ones told by a gap mark, so that nothing published meanwhile is lost or repeated (the browser's changes.subscribe { since }). latestSeq answers the seq published last. Since the review of slice WS-MV1 (n3) the stream has a life, the run of the image it belongs to (life), which subscribeCountingGaps:since:life: compares with a page's: seq goes on from the saved image's in every run, so a since of another life is replayed as a gap and the whole ring. A counting queue keeps its last place for a gap mark (m1).
- The backstop: every change announces itself — the code-modification primitives' own selectors announce since WS-MV1, and their private methods do too when anything but the build's load step or the code-modifying classes sends them (Behavior isCodeModifyingCaller:, the primitives' own check) —, and I count the code-modification epoch's advances the records cover (SystemChange >> advances) against the epoch itself, from the moment something listens (base: a subscriber or a registration after none, or a new life of the image, whose epoch starts again at 0). The advances no record covers when a flush looks — a primitive method a program compiled under another name, which announces nothing — are published at that flush as a gap, a gap mark to every counting queue and every dependent (ServiceSubscribers >> addGap:, CodeRegistry >> addGap:), so that they read again. A record arrives after its change, and PackageManager's class sequence makes all its advances before its one record. So every kernel method that announces says before its first advance how many it may make (changing:during:), and a flush in between leaves that many for the next one (underWay). One that ends without a record is a gap then. While a change is under way, a silent one may be told a flush later; it is never netted away.
- The registry (CodeRegistry; ADR-035 K.2, K5 (a)): register:for:base:implicit:, unregister:for:, releaseDependent:, registrationsOf: and, since slice WS-MV2, aspectsWithOwnersBeginning: (the browser's marks on what the MCP workspaces depend on) reach my turns, which keep the table of CodeAspect dependents (CodeAspect >> addDependent:), match every record I publish against it and deliver it as update:with:from: — after my subscribers, who stay dependents of every aspect.

Since slice WS-C8.1 I also remember, for every method change I publish, the epoch of the method's last change under { className. side. selector } — and since slice WS-MV2, for every record that replaces all the methods of a class (replacesMethods:: a new version, a removal, a definition under the name), its epoch under { className. nil. nil }, which counts as a change of each of them —: lastChangeEpochOf:side:selector: is a request that answers it (or nil) once every change notified before it has been handled — so it reflects every change announced before the request, whoever made it, through PackageManager or the direct path. PackageManager's staleness check of a save is that question (ADR-021 C.2: the method changed since the epoch the requester read it at).

Since slice WS-MV3b (ADR-035 K.4 item 6, WS-MV3's follow-ups) I also remember the writer of every class-level and global change under { name. nil. nil } — a class defined, changed in place, versioned or removed, a global bound or unbound (nameChangeKinds) —, so that a workspace's evaluation is refused, as at the method install point, when it would change a class or a global another writer changed last, or replace a class one of whose methods another writer changed last (conflictOfEvaluationForName:methods:, lastWritersOfName:methods:).

Since slice WS-MV7 (the administrator's decision D144) the checks compare writers, not workspaces: I keep the Claude Code session of every MCP workspace the endpoint names (client:ofWorkspace:, the first naming standing; writerClients), and a workspace's word stands for its session (SystemChange class >> writerNameOf:clients:, writerNameOf:, isSameWriter:as:), so that an evaluation of one workspace of a session may replace what another workspace of it changed last; every browser tab is one writer, the browser; another session, a workspace that named none, a tab and the image's own code stay other writers. Since slice WS-MV8 (the administrator's decision D146) the client the endpoint names may be the one writer name it was given for all of one's Claude Code sessions instead (manytalk mcp --writer), every workspace any session opened under it one writer.

Since slice WS-MV6 (the audit of WS-MV3b's second review; the administrator's decision D143) my service takes its protocol alone and plain data alone. Its reference is a class variable, which reflection reads (classVarNamed: 'Service'), so any evaluation may send it a message: my turns take only the selectors my class side sends (serviceProtocol; acceptsActorMessage:, ADR-017's amendment) — no private method of mine, no instVarAt:put: or perform:with: — and each takes its arguments only as plain data told by class without a message to them (SystemChange class >> classOf:, plain:ifNot:; plainDependent:ifNot:, isPlainSubscriber:), so that no object a program made runs a method of its class in my turn, where it could walk thisContext to my state. The application's packages are named once in a run of the image (applicationPackages:, the host's setup first), and restoreWriters: never names a writer of the image's own code; notify: takes a record from a workspace's evaluation only from the kernel's announcing methods (announcingMethods: a forged record of a change nobody made claimed the image's code for the evaluation), and no record of a workspace's evaluation — of any kind — takes the empty entry of the image's code that exists unless the install point found it absent when it checked the change (remember:at:kind:, noteAbsent:, takeAbsent:; the slice's review, M1). Every argument is compared with nil by identity, never asked isNil (M2). What stays: a message of my protocol sent past my class side names whatever its sender writes into it — a record naming another writer —, since a turn does not know its sender (ADR-035's notes of slice WS-MV6)."

Class {
	#name : #SystemChangeNotifier,
	#superclass : #IdentityObject,
	#instVars : [ 'subscribers', 'published', 'methodChanges', 'methodWriters', 'ring', 'ringCapacity', 'registry', 'base', 'covered', 'life', 'lastEpoch', 'underWay', 'applicationPackages', 'writerClients', 'applicationNamed', 'absentKeys', 'replacedNames' ],
	#classVars : [ 'Service' ],
	#category : 'System'
}

{ #category : #'class initialization' }
SystemChangeNotifier class >> initialize [
	"Boot phase (ADR-014 §1, §5; ADR-017 J): spawn the service and bind its reference, a constant
	the boot phase seals."
	Service := (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'SystemChangeNotifier';
			capacity: self mailboxCapacity;
			admission: #wait ])) reference
]

{ #category : #constants }
SystemChangeNotifier class >> mailboxCapacity [
	"How many accepted notifications may wait for their turn before a modifying process waits for room."
	^ 1024
]

{ #category : #querying }
SystemChangeNotifier class >> replacesMethods: aSystemChange [
	"Whether aSystemChange replaces every method of its class, both sides (slice WS-MV2; the review's M1): a new version (#classVersioned, its methods recompiled), a removal (#classRemoved, the methods unbound with the name) and a definition or declaration under the name (#classDefined, #classDeclared: a class made again, its methods new) — so that a save on an epoch read before is stale for each of them (lastChangeEpochOf:side:selector:), whichever methods the record names. A header change in place (#classChanged) replaces none the browser edits."
	^ #(#classVersioned #classRemoved #classDefined #classDeclared) includes: aSystemChange kind
]

{ #category : #constants }
SystemChangeNotifier class >> writerClientLimit [
	"The most workspaces whose Claude Code session I remember (D144): eight open at a time, and the ones a change journal names; past it a workspace is a writer of its own, the safe side."
	^ 4096
]

{ #category : #constants }
SystemChangeNotifier class >> serviceProtocol [
	"The selectors my service takes a turn of (acceptsActorMessage:; slice WS-MV6): those my class side sends it. Every other — a private method of mine, instVarAt:put:, perform:with: — is refused before it runs, whoever holds the reference."
	^ #(#changed: #underWay: #subscribe: #subscribeCountingGaps: #unsubscribe: #flushTo: #latestSeq #changesSince: #subscribeCountingGaps:since: #subscribeCountingGaps:since:life: #life #register:for:base:implicit: #unregister:for: #releaseDependent: #registrationsOf: #registrationOf:for: #aspectsWithOwnersBeginning: #lastWriterOf:side:selector: #keysOf:writtenBy: #isImageMethod:side:selector: #isImageName: #applicationPackages: #lastWritersOfName:methods: #isSameWriter:as: #client:ofSession: #restoreWriters: #writerNameOf: #lastChangeOf:side:selector:)
]

{ #category : #constants }
SystemChangeNotifier class >> hostProtocol [
	"Of serviceProtocol, what only the tools and the host send, never an evaluation of a workspace: it says whose code is whose."
	^ #(#applicationPackages: #client:ofSession: #restoreWriters:)
]

{ #category : #constants }
SystemChangeNotifier class >> announcingMethods [
	"The kernel's methods that build a change record and hand it to notify: from the process that made the change — { class. selector } pairs, a class side named by its metaclass, a class of a later package by its name (slice WS-MV6): the code-modification primitives' own selectors (System's extensions; since slice WS-K44 a method's install and removal announce from Behavior class's in:addSelector:withMethod: and in:removeSelector:, which the instance side's primAddSelector:withMethod: and primRemoveSelector: call), PackageManager's records and the sources writer's records of files on disk (its review's n2: a writer a workspace's test run makes announces from that run). notify: takes a record from a workspace's evaluation only from one of them, compared by identity with the method installed there (isAnnouncingCaller:), and changing:during: a change that begins."
	^ {
		{ Behavior class. #in:addSelector:withMethod: }.
		{ Behavior class. #in:removeSelector: }.
		{ Behavior class. #primDefine: }.
		{ Behavior class. #primReshape: }.
		{ Class. #primBind }.
		{ Class. #primUpdate: }.
		{ ValueClass class. #primNamed:fields:equalityKey:constraints: }.
		{ ValueClass class. #primNamed:fields:equalityKey:constraints:exportProjection: }.
		{ SystemDictionary. #primAt:put: }.
		{ SystemDictionary. #primRemoveKey: }.
		{ PackageManager. #applyClassUpdate: }.
		{ PackageManager. #applyNewClass:definition: }.
		{ PackageManager. #applyNewVersion:definition: }.
		{ PackageManager. #reshape:by:to:from: }.
		{ PackageManager. #abandoned:by:since:advances: }.
		{ PackageManager. #publish:for:warnings: }.
		{ PackageManager. #publishClass:of:replacing:since:advances:newMethods: }.
		{ PackageManager. #publishChangeOf:properties:lists:since:warnings:changes:methods: }.
		{ #SourcesWriter. #announce:in: } }
]

{ #category : #notifying }
SystemChangeNotifier class >> isAnnouncingCaller: aContextOrNil [
	"Whether aContextOrNil, the sender of notify:, runs one of announcingMethods — its method, a block's home method, the one installed in that class under that selector, by identity (slice WS-MV6)."
	| var code |
	aContextOrNil isNil ifTrue: [ ^ false ].
	code := aContextOrNil method.
	(code isKindOf: CompiledMethod) ifFalse: [ code := [ code method ] on: Error do: [ :error | error return: nil ] ].
	(code isKindOf: CompiledMethod) ifFalse: [ ^ false ].
	^ self announcingMethods anySatisfy: [ :pair | | class |
		class := (pair at: 1) isSymbol ifTrue: [ Smalltalk at: (pair at: 1) ifAbsent: [ nil ] ] ifFalse: [ pair at: 1 ].
		class ~~ nil and: [ (class compiledMethodAt: (pair at: 2) ifAbsent: [ nil ]) == code ] ]
]

{ #category : #constants }
SystemChangeNotifier class >> ringCapacity [
	"How many of the latest records the stream keeps for replay (ADR-035 K.3)."
	^ 1024
]

{ #category : #accessing }
SystemChangeNotifier class >> service [
	"The ActorReference of the service, or nil before the boot phase spawned it."
	^ Service
]

{ #category : #testing }
SystemChangeNotifier class >> isActive [
	"Whether notifications reach the service: it exists and the caller is not one of its turns."
	^ Service notNil and: [ Actor current ~~ Service ]
]

{ #category : #notifying }
SystemChangeNotifier class >> notify: aSystemChange [
	"Hand a copy of aSystemChange to the service (a one-way #changed:) after a code modification
	succeeded; answers aSystemChange. Nothing happens while the service is not active.
	The copy is a record of the notifier's own, made here in the notifying process (the second
	review of slice WS-MV3b): a SystemChange itself, never an instance of a subclass, its fields
	plain data — Symbols, fresh Strings, Integers, the vocabulary's kinds — and its writer, origin
	and tools the notifying process's own (SystemChange class >> plainRecordOf:writer:origin:tools:),
	which the kernel's records carry already — a record of a file on disk (isOnDisk; slice WS-MV5)
	named 'disk', which changes no writer's entry; anything else is refused with InvalidArgument, so
	that no object a program made reaches the service or a subscriber, where its methods would
	run with that process's authority. Since slice WS-K46 a record of a package kind (#packageDefined,
	#packageChanged, #packageRemoved) is taken only from PackageManager's own turn."
	| record |
	self isActive ifFalse: [ ^ aSystemChange ].
	"Since slice WS-MV6 a workspace's evaluation hands over only what the kernel's announcing
	methods built for a change they made: a record it built itself — a #methodChanged of the
	image's own method, which nobody changed — made it that method's latest writer, after which
	it replaced the method unasked (the re-check of D143, phase J)."
	(ChangeJournal isWorkspaceEvaluation and: [ (self isAnnouncingCaller: thisContext sender) not ]) ifTrue: [
		^ CodeChangeConflict signal: 'an evaluation or a test run in an MCP workspace does not announce a change itself: the code-modification methods announce what they change (addSelector:withMethod:, removeSelector:, Smalltalk at:put:, PackageManager apply:)' ].
	"Since slice WS-K46 a package's record is the one writer's: PackageManager announces what its
	registry changes, in its own turn (PackageManager isApplying), so that the registry's names
	(CodeRegistry >> notePackagesOf:) are those of the packages it holds — a record of a package
	any other process notifies, a test's forged one, is refused and names no package."
	((SystemChange classOf: aSystemChange) == SystemChange and: [ aSystemChange isPackageChange and: [ PackageManager isApplying not ] ]) ifTrue: [
		^ InvalidArgument signal: 'a package''s record is PackageManager''s: it announces what its registry changes (PackageManager apply: of a PackageDefinition or a PackageRemoval)' ].
	record := SystemChange
		plainRecordOf: aSystemChange
		writer: (((SystemChange classOf: aSystemChange) == SystemChange and: [ aSystemChange isOnDisk ])
			ifTrue: [ 'disk' ]
			ifFalse: [ ChangeJournal writer ])
		origin: ChangeJournal origin
		tools: ChangeJournal isThroughTools.
	record isNil ifTrue: [ ^ InvalidArgument signal: 'a change record is a SystemChange of plain data: Symbols, Strings, Integers, the kinds of SystemChange kinds' ].
	ChangeJournal announcement isNil
		ifTrue: [ Service send: #changed: with: record ]
		ifFalse: [ ChangeJournal announcement trueDuring: [ Service send: #changed: with: record ] ].
	^ aSystemChange
]

{ #category : #notifying }
SystemChangeNotifier class >> changing: anInteger during: aBlock [
	"aBlock's value. aBlock changes code, by at most anInteger advances of the code-modification epoch, and hands the record to notify: before it ends. My service knows of the change from before its first advance until after its record, so that a flush in between tells no gap for it. Every sender of notify: for a change of its own goes through here. Where code can't be changed, in a transaction or where no message may be sent, the service hears nothing, and the primitive refuses."
	| tell var told |
	(self isActive not or: [ Transaction isActive or: [ ChangeJournal isWorkspaceEvaluation and: [ (self isAnnouncingCaller: thisContext sender) not ] ] ]) ifTrue: [ ^ aBlock value ].
	tell := [ :count |
		ChangeJournal announcement isNil
			ifTrue: [ Service send: #underWay: with: count ]
			ifFalse: [ ChangeJournal announcement trueDuring: [ Service send: #underWay: with: count ] ] ].
	told := false.
	"A cancellation waits for the end of the inner ensure:, so none comes between the word and the note that it was given."
	^ [
		[ ] ensure: [
			[ tell value: anInteger.
			told := true ] on: Error do: [ :error | error return: nil ] ].
		aBlock value ] ensure: [ told ifTrue: [ tell value: anInteger negated ] ]
]

{ #category : #subscribing }
SystemChangeNotifier class >> subscribe: aSubscriber [
	"Offer every later change to aSubscriber, an ActorReference (systemChanged: aSystemChange) or
	the read-write SharedReference of a SharedQueue; a one-way message, InvalidArgument for
	anything else. Answers aSubscriber."
	(ServiceSubscribers isSubscriber: aSubscriber) ifFalse: [ ^ InvalidArgument signal: 'a change subscriber is an ActorReference or the SharedReference of a SharedQueue' ].
	self isActive ifFalse: [ ^ aSubscriber ].
	Service send: #subscribe: with: aSubscriber.
	^ aSubscriber
]

{ #category : #subscribing }
SystemChangeNotifier class >> subscribeCountingGaps: aQueueReference [
	"Offer every later change to the SharedQueue aQueueReference names, which is told what it misses by an Integer gap mark in their place (slice WS-MC1a: the MCP endpoint's feed, ADR-035 J.9); a one-way message. Answers aQueueReference."
	(ServiceSubscribers isSubscriber: aQueueReference) ifFalse: [ ^ InvalidArgument signal: 'a change subscriber is an ActorReference or the SharedReference of a SharedQueue' ].
	self isActive ifFalse: [ ^ aQueueReference ].
	Service send: #subscribeCountingGaps: with: aQueueReference.
	^ aQueueReference
]

{ #category : #subscribing }
SystemChangeNotifier class >> unsubscribe: aSubscriber [
	"Withdraw a subscription (a one-way message). Answers aSubscriber."
	self isActive ifFalse: [ ^ aSubscriber ].
	Service send: #unsubscribe: with: aSubscriber.
	^ aSubscriber
]

{ #category : #notifying }
SystemChangeNotifier class >> flush [
	"A request answering how many changes the service has published, once every message
	accepted before it has been handled — and a counting queue's pending gap mark put where it
	has room (slice WS-MC1a); 0 while the service is not active. The epoch is read before the request: of
	every change up to it the service knows by then that it began (changing:during:)."
	self isActive ifFalse: [ ^ 0 ].
	^ (Service request: #flushTo: with: RuntimeDiagnostics codeModificationEpoch) value
]

{ #category : #stream }
SystemChangeNotifier class >> latestSeq [
	"A request: the seq of the record published last (0 when none), once every message accepted before it has been handled — what a reader takes as its base before it reads (CodeAspect >> addDependent:base:); 0 while the service is not active (slice WS-MV1)."
	self isActive ifFalse: [ ^ 0 ].
	^ (Service request: #latestSeq) value
]

{ #category : #stream }
SystemChangeNotifier class >> changesSince: aSeq [
	"A request: { latest seq. the records published after aSeq, a read-only Array in seq order } — or { latest seq. nil. how many were missed } when aSeq is older than the ring (ringCapacity) — once every message accepted before it has been handled (slice WS-MV1; ADR-035 K.3)."
	self isActive ifFalse: [ ^ { 0. (Array new: 0) asReadOnlyCopy } asReadOnlyCopy ].
	^ (Service request: #changesSince: with: aSeq) value
]

{ #category : #stream }
SystemChangeNotifier class >> subscribeCountingGaps: aQueueReference since: aSeqOrNil [
	"A request: subscribe the SharedQueue aQueueReference names, counting what it misses (subscribeCountingGaps:), and, when aSeqOrNil is an Integer, first put on it the ring's records after aSeqOrNil — a gap mark first for those older than the ring —, in one turn; answers the latest seq (slice WS-MV1: the browser's changes.subscribe { since })."
	(ServiceSubscribers isSubscriber: aQueueReference) ifFalse: [ ^ InvalidArgument signal: 'a change subscriber is an ActorReference or the SharedReference of a SharedQueue' ].
	self isActive ifFalse: [ ^ 0 ].
	^ (Service request: #subscribeCountingGaps:since: with: aQueueReference with: aSeqOrNil) value
]

{ #category : #stream }
SystemChangeNotifier class >> subscribeCountingGaps: aQueueReference since: aSeqOrNil life: aLifeOrNil [
	"A request: as subscribeCountingGaps:since:, a since of another life (life) replayed as a gap and the whole ring; answers { latest seq. life } (the review of slice WS-MV1, n3: seq goes on from the saved image's in every run, so a page's since names its life too)."
	(ServiceSubscribers isSubscriber: aQueueReference) ifFalse: [ ^ InvalidArgument signal: 'a change subscriber is an ActorReference or the SharedReference of a SharedQueue' ].
	self isActive ifFalse: [ ^ { 0. nil } asReadOnlyCopy ].
	^ (Service request: #subscribeCountingGaps:since:life: withArguments: (Array with: aQueueReference with: aSeqOrNil with: aLifeOrNil)) value
]

{ #category : #stream }
SystemChangeNotifier class >> life [
	"A request: the stream's life, a number each run of the image has of its own, which a since must come with (n3); nil while the service is not active."
	self isActive ifFalse: [ ^ nil ].
	^ (Service request: #life) value
]

{ #category : #registry }
SystemChangeNotifier class >> register: aCodeAspect for: aDependent base: aSeqOrNil implicit: aBoolean [
	"Register aDependent with aCodeAspect from the base aSeqOrNil (CodeRegistry >> register:for:base:implicit:ring:latest:); a one-way message, ordered with the caller's own changes. Answers aDependent (slice WS-MV1)."
	(aCodeAspect isKindOf: CodeAspect) ifFalse: [ ^ InvalidArgument signal: 'register:for:base:implicit: takes a CodeAspect' ].
	CodeDependent on: aDependent.
	self isActive ifFalse: [ ^ aDependent ].
	Service send: #register:for:base:implicit: withArguments: (Array with: aCodeAspect with: aDependent with: aSeqOrNil with: aBoolean == true).
	^ aDependent
]

{ #category : #registry }
SystemChangeNotifier class >> unregister: aCodeAspect for: aDependentOrOwner [
	"Drop a registration (a one-way message). Answers aDependentOrOwner."
	self isActive ifFalse: [ ^ aDependentOrOwner ].
	Service send: #unregister:for: with: aCodeAspect with: aDependentOrOwner.
	^ aDependentOrOwner
]

{ #category : #registry }
SystemChangeNotifier class >> releaseDependent: aDependentOrOwner [
	"Drop every registration of the owner a CodeDependent or an owner word ('workspace w…', 'browser session 3') names — its workspace closed, its tab retired (ADR-035 K.2) —; a one-way message. Answers aDependentOrOwner."
	self isActive ifFalse: [ ^ aDependentOrOwner ].
	Service send: #releaseDependent: with: aDependentOrOwner.
	^ aDependentOrOwner
]

{ #category : #registry }
SystemChangeNotifier class >> registrationsOf: aDependentOrOwner [
	"A request: the owner's registrations counted by kind, a read-only Array of { kind. count } (watch without items, WS-MV3)."
	self isActive ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	^ (Service request: #registrationsOf: with: aDependentOrOwner) value
]

{ #category : #registry }
SystemChangeNotifier class >> registrationOf: aCodeAspect for: aDependentOrOwner [
	"A request: { base. implicit } of the registration, or nil."
	self isActive ifFalse: [ ^ nil ].
	^ (Service request: #registrationOf:for: with: aCodeAspect with: aDependentOrOwner) value
]

{ #category : #registry }
SystemChangeNotifier class >> aspectsWithOwnersBeginning: aPrefix [
	"A request: the registered aspects that an owner whose word begins with aPrefix holds, each with those owners — a read-only Array of read-only { aspect. owners } pairs, the owners Symbols — once every message accepted before it has been handled (slice WS-MV2: the browser's marks on what the MCP workspaces depend on, aPrefix 'workspace '; ADR-035 K.3)."
	self isActive ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	^ (Service request: #aspectsWithOwnersBeginning: with: aPrefix asString) value
]

{ #category : #querying }
SystemChangeNotifier class >> lastWriterOf: aClassName side: aSide selector: aSelector [
	"The writer word of the last change the service published for the method aSelector on the side aSide of the class aClassName names — 'workspace w…', 'browser session 3', 'evaluation in …' —, or nil; a request, answered once every change notified before it has been handled (the review of slice WS-MV3, M1). nil while the service is not active."
	self isActive ifFalse: [ ^ nil ].
	^ (Service request: #lastWriterOf:side:selector: withArguments: (Array with: aClassName asSymbol with: aSide with: aSelector asSymbol)) value
]

{ #category : #querying }
SystemChangeNotifier class >> keysOf: someKeys writtenBy: aWriter [
	"Those of someKeys — { className. side. selector } of a method, { name. nil. nil } of a class or a global — whose latest writer the service keeps is aWriter: a request, answered once every change notified before it has been handled. What the MCP endpoint notes of an evaluation's change is what the service took, never what the record says."
	self isActive ifFalse: [ ^ #() ].
	^ (Service request: #keysOf:writtenBy: with: someKeys asReadOnlyCopy with: aWriter) value
]

{ #category : #querying }
SystemChangeNotifier class >> conflictOfEvaluationIn: aBehavior selector: aSymbol [
	"Why a workspace's evaluation or test run may not install or remove aBehavior >> aSymbol, or nil (ADR-035 K.4 item 6; the review of slice WS-MV3, M1): the current writer is 'evaluation in workspace w…' and the method's latest change was another writer's — not this workspace's, not the endpoint's own (mcp, tools), not a recovery's or an unnamed one. A browser tab's evaluation, the tools, the build's load and a recovery pass."
	| session last side className |
	"Inside a transaction the install itself is refused before any effect (TransactionEffectError)."
	Transaction isActive ifTrue: [ ^ nil ].
	ChangeJournal isWorkspaceEvaluation ifFalse: [ ^ nil ].
	session := self sessionOfEvaluation.
	side := (Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ].
	className := Behavior nameOf: (Behavior instanceSideOf: aBehavior).
	last := self lastWriterOf: className side: side selector: aSymbol.
	(last isNil and: [ self isImageMethod: className side: side selector: aSymbol ]) ifTrue: [
		^ className asString, (side == #class ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', aSymbol asString, ' is the image''s own code, as the build loaded it: an evaluation does not replace or remove it. Read it (method_source) and save it with save_method on that base, which asks the user' ].
	(self isAnotherWriter: last than: session) ifFalse: [ ^ nil ].
	^ className asString, (side == #class ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', aSymbol asString, ' was changed last by ', last, ': an evaluation does not replace another writer''s version. Read it (method_source) and save it with save_method on that base, which asks the user'
]

{ #category : #'image code' }
SystemChangeNotifier class >> imageWriter [
	"The writer the image's own code counts as (the administrator's decision D143): what the build loaded — the kernel's and the system packages' methods, classes and globals, and without a project every package the image was built with — is another writer's to a workspace's evaluation, as a user's work is."
	^ 'image'
]

{ #category : #'image code' }
SystemChangeNotifier class >> isImageMethod: aClassName side: aSide selector: aSelector [
	"Whether the method is the image's own code (D143): it exists, no change of it was published, nor one that replaced its class — a changed header leaves the methods as they are —, and it belongs to a package the image was built with that is not the application's (isImagePackage:); a request, false while the service is not active."
	self isActive ifFalse: [ ^ false ].
	^ (Service request: #isImageMethod:side:selector: withArguments: (Array with: aClassName asSymbol with: aSide with: aSelector asSymbol)) value
]

{ #category : #'image code' }
SystemChangeNotifier class >> isImageName: aName [
	"Whether the name is bound to the image's own code (D143): no class-level or global change of it was published, and it names a class of a package the image was built with that is not the application's, or a global the build bound; a request, false while the service is not active."
	self isActive ifFalse: [ ^ false ].
	^ (Service request: #isImageName: with: aName asSymbol) value
]

{ #category : #'image code' }
SystemChangeNotifier class >> applicationPackages: someNamesOrNil [
	"Name the application's packages (manytalk serve --project, manytalk mcp --project; ADR-035 B.4): the packages the build loaded that are not the image's own code (D143), nil without a project. The host's setup sends it, in its own process; a workspace's evaluation is refused with CodeChangeConflict. Since slice WS-MV6 the first naming in a run of the image stands — the host's setup comes before any workspace —, so that a request sent to the service another way, past this check, names the kernel's packages the application's no more (the re-check of D143, phase J's service route): a later naming is refused with CodeChangeConflict."
	ChangeJournal isWorkspaceEvaluation ifTrue: [ ^ CodeChangeConflict signal: 'an evaluation does not name the application''s packages' ].
	self isActive ifFalse: [ ^ someNamesOrNil ].
	((Service request: #applicationPackages: with: (someNamesOrNil isNil ifTrue: [ nil ] ifFalse: [ (someNamesOrNil collect: [ :each | each asSymbol ]) asArray asReadOnlyCopy ])) value) == true
		ifFalse: [ ^ CodeChangeConflict signal: 'the application''s packages are named once in a run of the image, by the host''s setup: they are named already' ].
	^ someNamesOrNil
]

{ #category : #querying }
SystemChangeNotifier class >> nameChangeKinds [
	"The kinds of record that change what a name is bound to, whose writer I remember under the name (slice WS-MV3b): a class defined, changed in place, versioned or removed, a global bound or unbound (#globalBound). A declaration (#classDeclared) binds nothing."
	^ #(#classDefined #classChanged #classVersioned #classRemoved #globalBound)
]

{ #category : #querying }
SystemChangeNotifier class >> lastWritersOfName: aName methods: aBoolean [
	"A request: { what. writer } for the latest class-level or global change of aName — and with aBoolean for the latest change of each method of the class it names, both sides —, each what a text naming it ('Shape', 'Shape class >> area'), in the texts' order: the name's first, then the instance side, then the class side, each by selector. Answered once every change notified before it has been handled (slice WS-MV3b). Empty while the service is not active."
	self isActive ifFalse: [ ^ Array new: 0 ].
	^ ((Service request: #lastWritersOfName:methods: with: aName asSymbol with: aBoolean == true) value collect: [ :each |
		{ (each at: 2) isNil
			ifTrue: [ (each at: 1) asString ]
			ifFalse: [ (each at: 1) asString, ((each at: 2) == #class ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', (each at: 3) asString ].
		  each at: 4 } ]) sorted: [ :a :b | (a at: 1) <= (b at: 1) ]
]

{ #category : #querying }
SystemChangeNotifier class >> conflictOfEvaluationForName: aName methods: aBoolean [
	"Why a workspace's evaluation or test run may not change what aName is bound to — bind, rebind or unbind the name, change the class in place, declare or bind a new version of it —, or nil (slice WS-MV3b; ADR-035 K.4 item 6, WS-MV3's follow-up 1; as conflictOfEvaluationIn:selector: for a method): the current writer is 'evaluation in workspace w…' and the latest class-level or global change of aName — and, with aBoolean, for a change that replaces the class bound to it with its methods (a new version, a removal, a rebinding), the latest change of any of its methods — was another writer's: not this workspace's, not the endpoint's own (mcp, tools), not a recovery's or an unnamed writer's. A browser tab's evaluation, the tools, the build's load and a recovery pass."
	| session |
	Transaction isActive ifTrue: [ ^ nil ].
	ChangeJournal isWorkspaceEvaluation ifFalse: [ ^ nil ].
	session := self sessionOfEvaluation.
	(self isImageName: aName) ifTrue: [
		^ aName asString, ' is the image''s own code, as the build loaded it: an evaluation does not change, rebind or remove it. Read it (describe_class) and change it with the tools — define_class, remove_class — on that base, which ask the user' ].
	(self lastWritersOfName: aName methods: aBoolean) do: [ :pair |
		(self isAnotherWriter: (pair at: 2) than: session) ifTrue: [
			^ (pair at: 1), ' was changed last by ', (pair at: 2), ': an evaluation does not replace another writer''s version of a class, a global or a method. Read it (describe_class, method_source) and change it with the tools — define_class, remove_class, save_method — on that base, which ask the user' ] ].
	^ nil
]

{ #category : #querying }
SystemChangeNotifier class >> sessionOfEvaluation [
	"The session part of the current writer 'evaluation in …' (ChangeJournal writer), or nil."
	| writer prefix |
	writer := ChangeJournal writer.
	prefix := 'evaluation in '.
	((writer isKindOf: String) and: [ writer beginsWith: prefix ]) ifFalse: [ ^ nil ].
	^ writer copyFrom: prefix size + 1 to: writer size
]

{ #category : #querying }
SystemChangeNotifier class >> isAnotherWriter: aWriterOrNil than: aSession [
	"Whether the change aWriterOrNil made counts as another writer's for an evaluation of the session aSession: another writer as D144 names writers (SystemChange class >> writerNameOf:clients:; slice WS-MV7) — a workspace of the same Claude Code session is the same writer, every browser tab one —, the endpoint's own (mcp, tools), a recovery's and an unnamed one excepted. Two workspaces' words are compared by the service, which holds the clients (isSameWriter:as:, a request); any other pair here."
	| word |
	word := SystemChange sessionWordOf: aWriterOrNil.
	(word isNil or: [ word = aSession or: [ #('mcp' 'tools') includes: word ] ]) ifTrue: [ ^ false ].
	((word beginsWith: 'workspace ') and: [ (aSession isKindOf: String) and: [ aSession beginsWith: 'workspace ' ] ]) ifTrue: [
		self isActive ifFalse: [ ^ true ].
		^ ((Service request: #isSameWriter:as: with: word with: aSession) value) ~~ true ].
	^ (SystemChange writerNameOf: word clients: nil) ~= (SystemChange writerNameOf: aSession clients: nil)
]

{ #category : #writers }
SystemChangeNotifier class >> client: aClientOrNil ofWorkspace: aHandle [
	"Name the Claude Code session that opened the MCP workspace aHandle (open_workspace's client, ${CLAUDE_SESSION_ID}; the administrator's decision D144; slice WS-MV7), so that the conflict check counts every workspace of that session, and the same session after a restart, as one writer: the endpoint sends it when a workspace opens and for the workspaces the change journal names at its start. The first naming of a workspace stands; nil names none (the workspace a writer of its own). A request, ordered before the workspace's first call; a workspace's evaluation is refused with CodeChangeConflict. Answers aClientOrNil."
	ChangeJournal isWorkspaceEvaluation ifTrue: [ ^ CodeChangeConflict signal: 'an evaluation does not name the Claude Code session of a workspace' ].
	((aHandle isKindOf: String) and: [ aClientOrNil isNil or: [ aClientOrNil isKindOf: String ] ]) ifFalse: [ ^ InvalidArgument signal: 'client:ofWorkspace: takes a client String or nil and a workspace handle' ].
	self isActive ifFalse: [ ^ aClientOrNil ].
	(Service request: #client:ofSession: with: (aClientOrNil isNil ifTrue: [ nil ] ifFalse: [ aClientOrNil asString copy ]) with: 'workspace ', aHandle asString) value.
	^ aClientOrNil
]

{ #category : #writers }
SystemChangeNotifier class >> restoreWriters: somePairs [
	"Remember the latest writers the change journal names at a start (slice WS-MV7; WS-MV3's m5 for the endpoint's record, here for the install point's): somePairs { { className. side or nil. selector or nil }. writer word }, each kept where I know no writer of it — none recorded, or an unnamed one —, so that after a restart a workspace's evaluation is refused another writer's version as before it, and the same Claude Code session's own code stays its own (client:ofWorkspace: names the old workspaces' sessions). The endpoint's start sends it; a workspace's evaluation is refused with CodeChangeConflict. A request; answers somePairs."
	| plain |
	ChangeJournal isWorkspaceEvaluation ifTrue: [ ^ CodeChangeConflict signal: 'an evaluation does not restore the latest writers' ].
	self isActive ifFalse: [ ^ somePairs ].
	plain := (somePairs select: [ :each |
		each isArray and: [ each size = 2 and: [ (each at: 1) isArray and: [ (each at: 1) size = 3 and: [ (each at: 2) isKindOf: String ] ] ] ] ])
		collect: [ :each | | key |
			key := each at: 1.
			{ { (key at: 1) asSymbol. (key at: 2) ifNotNil: [ :side | side asSymbol ]. (key at: 3) ifNotNil: [ :selector | selector asSymbol ] } asReadOnlyCopy. (each at: 2) asString copy } asReadOnlyCopy ].
	(Service request: #restoreWriters: with: plain asArray asReadOnlyCopy) value.
	^ somePairs
]

{ #category : #writers }
SystemChangeNotifier class >> writerNameOf: aWriterOrNil [
	"The writer aWriterOrNil names as the conflict check compares writers (SystemChange class >> writerNameOf:clients: over the service's clients; D144) — a request when it is a workspace's, nil while the service is not active."
	| word |
	word := SystemChange sessionWordOf: aWriterOrNil.
	(word notNil and: [ word beginsWith: 'workspace ' ]) ifFalse: [ ^ SystemChange writerNameOf: word clients: nil ].
	self isActive ifFalse: [ ^ word ].
	^ (Service request: #writerNameOf: with: word) value
]

{ #category : #querying }
SystemChangeNotifier class >> lastChangeEpochOf: aClassName side: aSide selector: aSelector [
	"The code-modification epoch of the last change the service published for the method
	aSelector on the side aSide (#instance or #class) of the class aClassName names, or nil when
	it published none — a request, answered once every change notified before it has been
	handled, so it reflects every change announced before the question, whoever made it
	(PackageManager's staleness check, ADR-021 C.2). nil while the service is not active."
	self isActive ifFalse: [ ^ nil ].
	^ (Service request: #lastChangeOf:side:selector: withArguments: (Array with: aClassName asSymbol with: aSide with: aSelector asSymbol)) value
]

{ #category : #initialization }
SystemChangeNotifier >> initialize [
	subscribers := ServiceSubscribers sending: #systemChanged:.
	published := 0.
	methodChanges := Dictionary new.
	methodWriters := Dictionary new.
	ring := OrderedCollection new.
	ringCapacity := self class ringCapacity.
	registry := CodeRegistry new.
	writerClients := Dictionary new.
	absentKeys := OrderedCollection new.
	replacedNames := Set new.
	underWay := 0.
	self rebase
]

{ #category : #initialization }
SystemChangeNotifier >> ringCapacity: anInteger [
	"Keep anInteger records for replay (the tests make a notifier of their own, used as a plain object, with a small ring)."
	ringCapacity := anInteger.
	[ ring size > ringCapacity ] whileTrue: [ ring removeFirst ]
]

{ #category : #'actor behaviour' }
SystemChangeNotifier >> acceptsActorMessage: aSelector [
	"As my service's behaviour, a turn of my protocol alone (serviceProtocol; ADR-017's amendment, slice WS-MV6), and of hostProtocol from no evaluation of a workspace."
	((self class hostProtocol includes: aSelector) and: [ ChangeJournal isSentByWorkspaceEvaluation ]) ifTrue: [ ^ false ].
	^ self class serviceProtocol includes: aSelector
]

{ #category : #'plain data' }
SystemChangeNotifier >> isPlainSymbol: anObject [
	"Whether anObject is nil or a Symbol, told by its class without a message to it (slice WS-MV6): what my turns take as a class's name, a side or a selector."
	anObject == nil ifTrue: [ ^ true ].
	^ (SystemChange classOf: anObject) == Symbol
]

{ #category : #'plain data' }
SystemChangeNotifier >> isPlainText: anObject [
	"Whether anObject is nil, a Symbol or a String, told by its class (slice WS-MV6): a writer word, a client, a prefix."
	^ SystemChange isPlainName: anObject
]

{ #category : #'plain data' }
SystemChangeNotifier >> isPlainInteger: anObject [
	"Whether anObject is nil or an Integer, told by its class (slice WS-MV6): a seq, a base, a life."
	| class |
	anObject == nil ifTrue: [ ^ true ].
	class := SystemChange classOf: anObject.
	^ class == SmallInteger or: [ class == LargeInteger ]
]

{ #category : #'plain data' }
SystemChangeNotifier >> isPlainSubscriber: anObject [
	"Whether anObject is an ActorReference or a SharedReference, told by its class (slice WS-MV6; ServiceSubscribers class >> isSubscriber: asks the rest)."
	| class |
	class := SystemChange classOf: anObject.
	^ class == ActorReference or: [ class == SharedReference ]
]

{ #category : #'plain data' }
SystemChangeNotifier >> plainDependent: anObject ifNot: aBlock [
	"anObject as a dependent or an owner my registry takes — a CodeDependent of plain fields (its owner a String, its target an ActorReference or a SharedReference, its limit an Integer, its view nil or text), an owner word, or a target standing for itself — each told by its class without a message to it; aBlock's value otherwise (slice WS-MV6)."
	| class |
	class := SystemChange classOf: anObject.
	(class == String or: [ class == Symbol ]) ifTrue: [ ^ (self isOfAnotherSession: anObject) ifTrue: [ aBlock value ] ifFalse: [ SystemChange freshText: anObject ] ].
	(self isPlainSubscriber: anObject) ifTrue: [ ^ anObject ].
	class == CodeDependent ifFalse: [ ^ aBlock value ].
	((SystemChange isPlainName: anObject owner) and: [ anObject owner ~~ nil and: [ (self isPlainSubscriber: anObject target) and: [ (self isPlainInteger: anObject limit) and: [ SystemChange isPlainName: anObject view ] ] ] ])
		ifFalse: [ ^ aBlock value ].
	^ (self isOfAnotherSession: anObject owner) ifTrue: [ aBlock value ] ifFalse: [ anObject ]
]

{ #category : #'plain data' }
SystemChangeNotifier >> isOfAnotherSession: anOwnerWord [
	"Whether the running turn's message comes from a workspace's evaluation and anOwnerWord names a session that isn't its own: what
	a tab or another workspace listens to is not for an evaluation to change, or nobody would tell them of what it does."
	ChangeJournal isSentByWorkspaceEvaluation ifFalse: [ ^ false ].
	((anOwnerWord beginsWith: 'workspace ') or: [ (anOwnerWord beginsWith: 'browser session ') or: [ anOwnerWord = 'mcp' ] ]) ifFalse: [ ^ false ].
	^ anOwnerWord ~= (SystemChange sessionWordOf: ChangeJournal writerOfSender)
]

{ #category : #notifying }
SystemChangeNotifier >> changed: aSystemChange [
	"A turn of the service: count the epochs the record covers (the backstop), number it and name
	its package (published:package:), keep it in the ring lightened — no code object, so that
	stage C's re-form reclaims what it replaced (SystemChange >> lightened:) —, remember a method
	change's epoch under its method, then offer it to every subscriber and deliver it, light, to
	the dependents of the aspects it touches."
	| record change light |
	"Only a record of the notifier's own, of plain data, is taken (notify:'s copy; a record sent to
	the service by another way is copied, or dropped, here, by its class, with no message to it)."
	record := SystemChange plainRecordOf: aSystemChange.
	record isNil ifTrue: [ ^ self ].
	"One that a workspace's evaluation sends here itself, past notify:, tells of no change that was made: nobody hears of it."
	(ChangeJournal isSentByWorkspaceEvaluation and: [ ChangeJournal announcement valueOfSender ~~ true ]) ifTrue: [ ^ self ].
	self account: record.
	published := published + 1.
	change := record published: published package: (registry packageOfChange: record).
	light := change lightened: (CodeAspect aspectsTouchedBy: change packageOf: [ :category | registry packageOfCategory: category ]).
	ring addLast: light.
	ring size > ringCapacity ifTrue: [ ring removeFirst ].
	change isMethodChange ifTrue: [
		methodChanges
			at: { change className. change side. change selector }
			put: change epoch.
		"A method that the system wrote anew for a variable's new name, or a recovery installed again, stays
		the one's who wrote it."
		(change isRewritten or: [ change origin = 'recovery' and: [ (methodWriters at: { change className. change side. change selector } ifAbsent: [ nil ]) notNil ] ]) ifFalse: [
			self remember: change writer at: { change className. change side. change selector } kind: change kind ] ].
	((self class nameChangeKinds includes: change kind) and: [ change kind ~~ #classChanged ]) ifTrue: [ replacedNames add: change className ].
	(self class replacesMethods: change) ifTrue: [
		methodChanges
			at: { change className. nil. nil }
			put: change epoch ].
	(self class nameChangeKinds includes: change kind) ifTrue: [
		self remember: change writer at: { change className. nil. nil } kind: change kind ].
	"The methods that came with the class, after its name, which says whose it is. One that nobody typed stays the one's who wrote it."
	change methodsAlong do: [ :each |
		| key |
		key := { each at: 1. each at: 2. each at: 3 }.
		change kind == #classChanged ifTrue: [ methodChanges at: key put: change epoch ].
		(each at: 4) ifFalse: [ self remember: change writer at: key kind: #methodAdded ] ].
	registry notePackagesOf: change.
	subscribers publish: change.
	registry deliver: change light: light
]

{ #category : #stream }
SystemChangeNotifier >> remember: aWriterOrNil at: aKey [
	"remember:at:kind: for a record whose kind adds what it names."
	^ self remember: aWriterOrNil at: aKey kind: nil
]

{ #category : #stream }
SystemChangeNotifier >> remember: aWriterOrNil at: aKey kind: aKindOrNil [
	"Remember aWriterOrNil as the latest writer of the method or the name aKey names — unless it is a workspace's evaluation's and the latest is another writer's: the install point refuses such a change before it is made (conflictOfEvaluationIn:selector:, conflictOfEvaluationForName:methods:), so a record that claims one was not made by the kernel, and a workspace may not become another writer's version's latest writer by notifying one (the second review of slice WS-MV3b). Since slice WS-MV6 (its review's M1) the image's own code's empty entry is the image's, another writer's (D143): a workspace's evaluation's record — of any kind, through any announcing method or sent to me directly — takes no empty entry of a method or a name that is the image's own now (isImageKey:) unless the install point found it absent when it checked the change (takeAbsent:, noted by isImageMethod:side:selector: and isImageName:), so that only what the evaluation itself added — a new method, a class or a global under a new name — is its own, and no record makes it the writer of image code that exists."
	| session |
	session := SystemChange workspaceEvaluationSessionOf: aWriterOrNil.
	session == nil ifTrue: [ ^ methodWriters at: aKey put: aWriterOrNil ].
	(self isAnotherWriter: (methodWriters at: aKey ifAbsent: [ nil ]) than: session) ifTrue: [ ^ self ].
	((methodWriters includesKey: aKey) not and: [ (self isImageKey: aKey) and: [ (self takeAbsent: aKey) not ] ]) ifTrue: [ ^ self ].
	methodWriters at: aKey put: aWriterOrNil
]

{ #category : #'image code' }
SystemChangeNotifier class >> absentLimit [
	"How many keys the install point found absent I remember until their record comes (noteAbsent:; slice WS-MV6): one per change being made, the oldest going first."
	^ 1024
]

{ #category : #'image code' }
SystemChangeNotifier >> noteAbsent: aKey [
	"The install point asked of aKey — a method's { className. side. selector }, a name's { name. nil. nil } — while it did not exist (isImageMethod:side:selector:, isImageName:; slice WS-MV6): the change it checked may add it, and its record may then make its maker the writer (remember:at:kind:)."
	(absentKeys includes: aKey) ifTrue: [ ^ self ].
	absentKeys addLast: aKey.
	absentKeys size > self class absentLimit ifTrue: [ absentKeys removeFirst ]
]

{ #category : #'image code' }
SystemChangeNotifier >> takeAbsent: aKey [
	"Whether the install point found aKey absent before its record came — the change added it —, the note taken (slice WS-MV6)."
	(absentKeys includes: aKey) ifFalse: [ ^ false ].
	absentKeys remove: aKey.
	^ true
]

{ #category : #'image code' }
SystemChangeNotifier >> isImageKey: aKey [
	"Whether aKey — { className. side. selector } of a method, { name. nil. nil } of a name — names the image's own code now (isImageMethod:side:selector:, isImageName:; slice WS-MV6)."
	(aKey at: 2) == nil ifTrue: [ ^ self isImageName: (aKey at: 1) ].
	^ self isImageMethod: (aKey at: 1) side: (aKey at: 2) selector: (aKey at: 3)
]

{ #category : #writers }
SystemChangeNotifier >> client: aClientOrNil ofSession: aSessionWord [
	"A request (the class side's client:ofWorkspace:): remember the Claude Code session of the workspace aSessionWord names, unless it was named before — the first naming stands (D144; slice WS-MV7). Answers true."
	"Since slice WS-MV6 the arguments are plain text, told by class, or nothing is noted."
	((self isPlainText: aClientOrNil) and: [ aSessionWord ~~ nil and: [ self isPlainText: aSessionWord ] ]) ifFalse: [ ^ true ].
	(aSessionWord beginsWith: 'workspace ') ifFalse: [ ^ true ].
	(writerClients includesKey: aSessionWord) ifTrue: [ ^ true ].
	writerClients size >= self class writerClientLimit ifTrue: [ ^ true ].
	writerClients at: (SystemChange freshText: aSessionWord) put: (SystemChange freshText: aClientOrNil).
	^ true
]

{ #category : #writers }
SystemChangeNotifier >> restoreWriters: somePairs [
	"A request (the class side's): each { key. writer } kept where no writer of key is known — none recorded, or nil. Since slice WS-MV6 only plain data is taken — a read-only Array of { { Symbol. Symbol or nil. Symbol or nil }. writer text } pairs, told by class, anything else answering false —, and no pair names a writer of the image's own code (isImageKey:): the journal of a session never holds one — under a project the kernel's code is refused the tools (B.5) —, and a request sent another way would have claimed it. Answers true."
	| plain |
	plain := SystemChange plain: somePairs ifNot: [ ^ false ].
	(plain == nil or: [ (SystemChange isArray: plain) not ]) ifTrue: [ ^ false ].
	(plain allSatisfy: [ :each | (SystemChange isArray: each) and: [ each size = 2 and: [ (SystemChange isArray: (each at: 1)) and: [ (each at: 1) size = 3 and: [ ((each at: 1) allSatisfy: [ :part | self isPlainSymbol: part ]) and: [ (each at: 1) first notNil and: [ (each at: 2) notNil and: [ self isPlainText: (each at: 2) ] ] ] ] ] ] ] ])
		ifFalse: [ ^ false ].
	plain do: [ :each |
		((methodWriters at: (each at: 1) ifAbsent: [ nil ]) isNil and: [ (self isImageKey: (each at: 1)) not ]) ifTrue: [
			methodWriters at: (each at: 1) put: (each at: 2) ] ].
	^ true
]

{ #category : #writers }
SystemChangeNotifier >> writerNameOf: aWriterOrNil [
	"A request (the class side's): the writer aWriterOrNil names, over my clients (D144); nil for anything that is no text (slice WS-MV6)."
	(self isPlainText: aWriterOrNil) ifFalse: [ ^ nil ].
	^ SystemChange writerNameOf: aWriterOrNil clients: writerClients
]

{ #category : #writers }
SystemChangeNotifier >> isSameWriter: aWriterOrNil as: aSession [
	"A request (the class side's isAnotherWriter:than:): whether the two words name one writer over my clients — two workspaces of one Claude Code session (D144)."
	| name |
	((self isPlainText: aWriterOrNil) and: [ self isPlainText: aSession ]) ifFalse: [ ^ false ].
	name := SystemChange writerNameOf: aWriterOrNil clients: writerClients.
	^ name notNil and: [ name = (SystemChange writerNameOf: aSession clients: writerClients) ]
]

{ #category : #writers }
SystemChangeNotifier >> isAnotherWriter: aWriterOrNil than: aSession [
	"The class side's isAnotherWriter:than: in my own turn, over my clients."
	| word |
	word := SystemChange sessionWordOf: aWriterOrNil.
	(word isNil or: [ word = aSession or: [ #('mcp' 'tools') includes: word ] ]) ifTrue: [ ^ false ].
	^ (self isSameWriter: word as: aSession) not
]

{ #category : #backstop }
SystemChangeNotifier >> epochNow [
	"The code-modification epoch now; a fall below the last one read is a new life of the image, whose epoch starts again at 0: the count starts again with it."
	| now |
	now := RuntimeDiagnostics codeModificationEpoch.
	(lastEpoch notNil and: [ now < lastEpoch ]) ifTrue: [
		base := 0.
		covered := 0.
		underWay := 0 ].
	lastEpoch := now.
	^ now
]

{ #category : #backstop }
SystemChangeNotifier >> rebase [
	"Count the epoch's advances from now on (something listens again after nothing did)."
	base := RuntimeDiagnostics codeModificationEpoch.
	lastEpoch := base.
	covered := 0
]

{ #category : #stream }
SystemChangeNotifier >> life [
	"A request: the stream's life (the review of slice WS-MV1, n3) — the run of the image it belongs to, named by when that run began, the wall clock's milliseconds less the run's own (RuntimeDiagnostics heap's elapsedMillis): the same through a run, another in the next, since seq goes on from the saved image's in every run, so that a page's since names its run too. Kept once read; two readings of one run differ by the time between the two clocks, far below the two seconds within which they are taken for one; 0 where the host serves no clock."
	| clock elapsed start |
	clock := SystemChange clockMillis.
	clock isNil ifTrue: [ ^ life ifNil: [ 0 ] ].
	elapsed := [ RuntimeDiagnostics heap at: 7 ] on: Error do: [ :error | error return: nil ].
	elapsed isNumber ifFalse: [ ^ life ifNil: [ life := clock ] ].
	start := clock - elapsed truncated.
	(life notNil and: [ (start - life) abs < 2000 ]) ifTrue: [ ^ life ].
	life := start.
	^ life
]

{ #category : #backstop }
SystemChangeNotifier >> isListened [
	"Whether a subscriber or a registration listens."
	^ subscribers isEmpty not or: [ registry isEmpty not ]
]

{ #category : #backstop }
SystemChangeNotifier >> account: aSystemChange [
	"Count the advances aSystemChange covers."
	self epochNow.
	covered := covered + aSystemChange advances
]

{ #category : #backstop }
SystemChangeNotifier >> underWay: anInteger [
	"A turn of the service: a change that advances the epoch at most anInteger times has begun, or, for a negative number, one has ended, its record here or never to come (the class side's changing:during:). What an evaluation of a workspace sends me itself is passed over: it could hide a silent change."
	(anInteger ~~ nil and: [ self isPlainInteger: anInteger ]) ifFalse: [ ^ self ].
	(ChangeJournal isSentByWorkspaceEvaluation and: [ ChangeJournal announcement valueOfSender ~~ true ]) ifTrue: [ ^ self ].
	self epochNow.
	underWay := underWay + anInteger max: 0
]

{ #category : #backstop }
SystemChangeNotifier >> checkUnannouncedTo: anEpoch [
	"At a flush: the epoch's advances from the base to anEpoch that no record covers and no change under way explains are changes that announced nothing — published as a gap at once, at the first flush that sees them (the review of slice WS-MV1, M1: a gate's one flush must see them). anEpoch is the one that the flush's sender read, since of a later change I may have the advance and not yet heard that it began. Answers the gap published, 0 when none."
	| now shortfall |
	now := self epochNow.
	covered > (now - base) ifTrue: [ covered := now - base ].
	shortfall := (anEpoch min: now) - base - covered - underWay.
	shortfall > 0 ifFalse: [ ^ 0 ].
	covered := covered + shortfall.
	subscribers addGap: shortfall.
	registry addGap: shortfall.
	^ shortfall
]

{ #category : #stream }
SystemChangeNotifier >> latestSeq [
	"A request: the seq published last."
	^ published
]

{ #category : #stream }
SystemChangeNotifier >> changesSince: aSeq [
	"A request (the class side's): { latest. records } or { latest. nil. missed }."
	| since oldest |
	since := (aSeq ~~ nil and: [ self isPlainInteger: aSeq ]) ifTrue: [ aSeq max: 0 ] ifFalse: [ 0 ].
	since >= published ifTrue: [ ^ { published. (Array new: 0) asReadOnlyCopy } asReadOnlyCopy ].
	oldest := ring isEmpty ifTrue: [ published + 1 ] ifFalse: [ ring first seq ].
	since < (oldest - 1) ifTrue: [ ^ { published. nil. oldest - 1 - since } asReadOnlyCopy ].
	^ { published. (ring select: [ :each | each seq > since ]) asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #stream }
SystemChangeNotifier >> subscribeCountingGaps: aQueueReference since: aSeqOrNil life: aLifeOrNil [
	"A request (the class side's): subscribe and replay in one turn — a since of another life than this one (n3) replays the whole ring after a gap mark of at least one, so that the page reads its views again —; answers { latest seq. life }."
	| latest |
	((self isPlainSubscriber: aQueueReference) and: [ (self isPlainInteger: aSeqOrNil) and: [ self isPlainInteger: aLifeOrNil ] ]) ifFalse: [ ^ { published. self life } asReadOnlyCopy ].
	self isListened ifFalse: [ self rebase ].
	(aSeqOrNil ~~ nil and: [ aLifeOrNil ~~ nil and: [ aLifeOrNil ~= self life ] ])
		ifTrue: [
			subscribers
				addCounting: aQueueReference
				replaying: ring asArray
				missed: (ring isEmpty ifTrue: [ 1 ] ifFalse: [ (ring first seq - 1) max: 1 ]).
			^ { published. self life } asReadOnlyCopy ].
	latest := self subscribeCountingGaps: aQueueReference since: aSeqOrNil.
	^ { latest. self life } asReadOnlyCopy
]

{ #category : #stream }
SystemChangeNotifier >> subscribeCountingGaps: aQueueReference since: aSeqOrNil [
	"A request (the class side's): subscribe and replay in one turn; answers the latest seq."
	| answer |
	((self isPlainSubscriber: aQueueReference) and: [ self isPlainInteger: aSeqOrNil ]) ifFalse: [ ^ published ].
	self isListened ifFalse: [ self rebase ].
	aSeqOrNil == nil ifTrue: [
		subscribers addCounting: aQueueReference.
		^ published ].
	answer := self changesSince: aSeqOrNil.
	(answer at: 2) isNil
		ifTrue: [ subscribers addCounting: aQueueReference replaying: (ring asArray) missed: (answer at: 3) ]
		ifFalse: [ subscribers addCounting: aQueueReference replaying: (answer at: 2) missed: 0 ].
	^ published
]

{ #category : #registry }
SystemChangeNotifier >> register: aCodeAspect for: aDependent base: aSeqOrNil implicit: aBoolean [
	"A turn: the registration (CodeRegistry), from now on counted by the backstop if nothing listened before. Since slice WS-MV6 of plain data alone: a CodeAspect of plain fields, a plain dependent (plainDependent:ifNot:), an Integer or nil, a Boolean."
	| aspect dependent |
	aspect := SystemChange plain: aCodeAspect ifNot: [ ^ self ].
	(SystemChange classOf: aspect) == CodeAspect ifFalse: [ ^ self ].
	dependent := self plainDependent: aDependent ifNot: [ ^ self ].
	(self isPlainInteger: aSeqOrNil) ifFalse: [ ^ self ].
	self isListened ifFalse: [ self rebase ].
	registry register: aspect for: dependent base: aSeqOrNil implicit: aBoolean == true ring: ring latest: published
]

{ #category : #registry }
SystemChangeNotifier >> unregister: aCodeAspect for: aDependentOrOwner [
	"A one-way turn: drop a registration — of plain data alone (slice WS-MV6)."
	| aspect |
	aspect := SystemChange plain: aCodeAspect ifNot: [ ^ self ].
	(SystemChange classOf: aspect) == CodeAspect ifFalse: [ ^ self ].
	registry unregister: aspect for: (self plainDependent: aDependentOrOwner ifNot: [ ^ self ])
]

{ #category : #registry }
SystemChangeNotifier >> releaseDependent: aDependentOrOwner [
	"A one-way turn: drop every registration of the owner — of plain data alone (slice WS-MV6)."
	registry release: (self plainDependent: aDependentOrOwner ifNot: [ ^ self ])
]

{ #category : #registry }
SystemChangeNotifier >> registrationsOf: aDependentOrOwner [
	"A request: the owner's registrations counted by kind; none for anything that is no plain dependent or owner (slice WS-MV6)."
	^ registry registrationsOf: (self plainDependent: aDependentOrOwner ifNot: [ ^ (Array new: 0) asReadOnlyCopy ])
]

{ #category : #registry }
SystemChangeNotifier >> registrationOf: aCodeAspect for: aDependentOrOwner [
	"A request: { base. implicit } of a registration, or nil — nil too for anything that is no plain data (slice WS-MV6)."
	| aspect |
	aspect := SystemChange plain: aCodeAspect ifNot: [ ^ nil ].
	(SystemChange classOf: aspect) == CodeAspect ifFalse: [ ^ nil ].
	^ registry registrationOf: aspect for: (self plainDependent: aDependentOrOwner ifNot: [ ^ nil ])
]

{ #category : #registry }
SystemChangeNotifier >> aspectsWithOwnersBeginning: aPrefix [
	"A request (the class side's); none for a prefix that is no text (slice WS-MV6)."
	(aPrefix ~~ nil and: [ self isPlainText: aPrefix ]) ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	^ registry aspectsWithOwnersBeginning: (SystemChange freshText: aPrefix)
]

{ #category : #accessing }
SystemChangeNotifier >> registry [
	"My dependency registry (the tests' plain notifiers read it)."
	^ registry
]

{ #category : #accessing }
SystemChangeNotifier >> ring [
	"The records kept for replay, in seq order (the tests' plain notifiers read it)."
	^ ring
]

{ #category : #querying }
SystemChangeNotifier >> lastWriterOf: aClassName side: aSide selector: aSelector [
	"A request: the writer word of the last change published for the method, or nil (none, or no writer named; anything that is no Symbol, slice WS-MV6)."
	((self isPlainSymbol: aClassName) and: [ (self isPlainSymbol: aSide) and: [ self isPlainSymbol: aSelector ] ]) ifFalse: [ ^ nil ].
	^ methodWriters at: { aClassName. aSide. aSelector } ifAbsent: [ nil ]
]

{ #category : #querying }
SystemChangeNotifier >> keysOf: someKeys writtenBy: aWriter [
	"A request (the class side's): the keys among someKeys whose latest writer I keep is aWriter; none for anything but plain data."
	| keys |
	keys := SystemChange plain: someKeys ifNot: [ ^ #() ].
	((SystemChange isArray: keys) and: [ aWriter ~~ nil and: [ self isPlainText: aWriter ] ]) ifFalse: [ ^ #() ].
	^ (keys select: [ :each | (methodWriters at: each ifAbsent: [ nil ]) = aWriter ]) asReadOnlyCopy
]

{ #category : #'image code' }
SystemChangeNotifier >> applicationPackages: someSymbolsOrNil [
	"A request (the class side's): remember the application's package names, nil for none — once in a run of the image (slice WS-MV6): the host's setup names them before any workspace exists, and a later naming, sent another way, is refused (false), so that no request names the kernel's packages the application's. A naming is a read-only Array of Symbols or nil, told by class. Answers whether it was taken."
	| names |
	"A run is told by the stream's life (life), which needs the host's clock: where it serves
	none (life 0) the naming stays open, so that a saved image restarted is named again."
	(applicationNamed ~~ nil and: [ applicationNamed ~= 0 and: [ applicationNamed = self life ] ]) ifTrue: [ ^ false ].
	names := SystemChange plain: someSymbolsOrNil ifNot: [ ^ false ].
	(names == nil or: [ (SystemChange isArray: names) and: [ names allSatisfy: [ :each | each ~~ nil and: [ self isPlainSymbol: each ] ] ] ]) ifFalse: [ ^ false ].
	applicationPackages := names.
	applicationNamed := self life.
	^ true
]

{ #category : #'image code' }
SystemChangeNotifier >> isImagePackage: aPackageName [
	"Whether aPackageName names a package the image was built with (Smalltalk packages, the records of the manifests) that is not one of the application's (ADR-035 B.5's kernel test; D143). A package defined at run time is the application's."
	| name |
	aPackageName == nil ifTrue: [ ^ false ].
	(SystemChange isPlainName: aPackageName) ifFalse: [ ^ false ].
	name := aPackageName asSymbol.
	(applicationPackages notNil and: [ applicationPackages includes: name ]) ifTrue: [ ^ false ].
	^ Smalltalk packages anySatisfy: [ :each | each name asSymbol == name ]
]

{ #category : #'image code' }
SystemChangeNotifier >> isImageMethod: aClassName side: aSide selector: aSelector [
	"A request (the class side's): whether the method exists, no writer of it is recorded, its class is the one the build loaded, its header changed or not (replacedNames), and its package — the one its extension category names, else its class's — is an image package. Since slice WS-MV6 a method that does not exist is noted absent (noteAbsent:): the install point asks before an evaluation adds it."
	| class behavior method |
	((self isPlainSymbol: aClassName) and: [ (self isPlainSymbol: aSide) and: [ self isPlainSymbol: aSelector ] ]) ifFalse: [ ^ false ].
	(methodWriters includesKey: { aClassName. aSide. aSelector }) ifTrue: [ ^ false ].
	"A header that changed in place left the class its methods: whoever changed it wrote none of them."
	(replacedNames includes: aClassName) ifTrue: [ ^ false ].
	class := Smalltalk at: aClassName ifAbsent: [ nil ].
	(class ~~ nil and: [ (Behavior isClass: class) ]) ifFalse: [ self noteAbsent: { aClassName. aSide. aSelector }. ^ false ].
	behavior := aSide == #class ifTrue: [ (Behavior classOf: class) ] ifFalse: [ class ].
	method := Behavior methodOf: behavior at: aSelector.
	method == nil ifTrue: [ self noteAbsent: { aClassName. aSide. aSelector }. ^ false ].
	^ self isImagePackage: ((registry packageOfCategory: method category) ifNil: [ (Behavior packageOf: class) ])
]

{ #category : #'image code' }
SystemChangeNotifier >> isImageName: aName [
	"A request (the class side's): whether the name is bound, no class-level or global writer of it is recorded, and it names a class of an image package or a global that is no class. Since slice WS-MV6 a name that is not bound is noted absent (noteAbsent:)."
	| bound |
	(aName ~~ nil and: [ self isPlainSymbol: aName ]) ifFalse: [ ^ false ].
	(methodWriters includesKey: { aName. nil. nil }) ifTrue: [ ^ false ].
	(Smalltalk includesKey: aName) ifFalse: [ self noteAbsent: { aName. nil. nil }. ^ false ].
	bound := Smalltalk at: aName.
	(Behavior isClass: bound) ifFalse: [ ^ true ].
	^ self isImagePackage: (Behavior packageOf: bound)
]

{ #category : #querying }
SystemChangeNotifier >> lastWritersOfName: aName methods: aBoolean [
	"A request (the class side's): { name. side. selector. writer } — side and selector nil for the name's own — for the name's latest class-level or global change, then, with aBoolean, for each method of the class it names whose latest change named a writer; read-only, of values alone."
	| out |
	(aName ~~ nil and: [ self isPlainSymbol: aName ]) ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	out := OrderedCollection new.
	(methodWriters at: { aName. nil. nil } ifAbsent: [ nil ]) ifNotNil: [ :writer | out add: { aName. nil. nil. writer } asReadOnlyCopy ].
	aBoolean == true ifTrue: [
		methodWriters keysAndValuesDo: [ :key :writer |
			((key at: 1) = aName and: [ (key at: 2) notNil and: [ writer notNil ] ]) ifTrue: [
				out add: { aName. key at: 2. key at: 3. writer } asReadOnlyCopy ] ] ].
	^ out asArray asReadOnlyCopy
]

{ #category : #querying }
SystemChangeNotifier >> lastChangeOf: aClassName side: aSide selector: aSelector [
	"A request: the epoch of the last change published for the method, or nil — the method's own record's, or since slice WS-MV2 a later record that replaced every method of its class (replacesMethods:), whichever is later."
	| method class |
	((self isPlainSymbol: aClassName) and: [ (self isPlainSymbol: aSide) and: [ self isPlainSymbol: aSelector ] ]) ifFalse: [ ^ nil ].
	method := methodChanges at: { aClassName. aSide. aSelector } ifAbsent: [ nil ].
	class := methodChanges at: { aClassName. nil. nil } ifAbsent: [ nil ].
	method isNil ifTrue: [ ^ class ].
	class == nil ifTrue: [ ^ method ].
	^ method max: class
]

{ #category : #notifying }
SystemChangeNotifier >> flush [
	"flushTo: the epoch now."
	^ self flushTo: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #notifying }
SystemChangeNotifier >> flushTo: anEpoch [
	"A request: how many changes have been published so far — the seq published last —; the backstop's check first (checkUnannouncedTo:), then the counting subscribers' and the dependents' pending gap marks are put."
	(anEpoch ~~ nil and: [ self isPlainInteger: anEpoch ]) ifTrue: [ self checkUnannouncedTo: anEpoch ].
	subscribers flushGaps.
	registry flushGaps.
	^ published
]

{ #category : #subscribing }
SystemChangeNotifier >> subscribe: aSubscriber [
	(self isPlainSubscriber: aSubscriber) ifFalse: [ ^ self ].
	self isListened ifFalse: [ self rebase ].
	subscribers add: aSubscriber
]

{ #category : #subscribing }
SystemChangeNotifier >> subscribeCountingGaps: aQueueReference [
	(self isPlainSubscriber: aQueueReference) ifFalse: [ ^ self ].
	self isListened ifFalse: [ self rebase ].
	subscribers addCounting: aQueueReference
]

{ #category : #subscribing }
SystemChangeNotifier >> unsubscribe: aSubscriber [
	(self isPlainSubscriber: aSubscriber) ifFalse: [ ^ self ].
	subscribers remove: aSubscriber
]

{ #category : #subscribing }
SystemChangeNotifier >> subscriberCount [
	"A request: how many subscribers there are."
	^ subscribers size
]

{ #category : #printing }
SystemChangeNotifier >> printOn: aStream [
	aStream nextPutAll: 'a SystemChangeNotifier('; print: published; nextPutAll: ' published)'
]
