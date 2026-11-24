"I am the system change notifier (ADR-014 §5; ADR-017 J): on my class side the façade and the sealed reference of the service actor, on my instance side its behaviour. The code-modification methods — Behavior >> addSelector:withMethod: and removeSelector:, ValueClass named:fields:..., SystemDictionary >> at:put: — hand me an immutable SystemChange after their primitive succeeded (notify:, a one-way #changed: message), and each of my turns offers it to my subscribers (ServiceSubscribers): actor references receive systemChanged: aSystemChange, SharedQueues receive the change while they have room — I never wait for a subscriber. Changes are offered in acceptance order (§15.3), so the changes one process makes arrive in the order it made them, with increasing epochs.

subscribeCountingGaps: (since slice WS-MC1a; ADR-035 J.9) subscribes a SharedQueue that counts what it misses: a change it has no room for is not lost silently, since an Integer gap mark — how many it missed — is put on it in their place as soon as it has room, at the next change or at the next flush (ServiceSubscribers >> addCounting:). subscribe: and unsubscribe: (an ActorReference or the SharedReference of a SharedQueue) are one-way messages, ordered with the subscriber's own modifications; flush is a request that answers — the number of changes published so far — once every message accepted before it has been handled, so a test notifies, flushes, and reads its queue. My class-side initialize spawns the service in the boot phase with a bounded mailbox that admits by waiting (Companion §3.2); nothing is notified before it exists (the early boot phase, a pre-boot image) or from its own turns. The image carries it idle (ADR-017 H). The web class browser of M7 is the first planned subscriber (ADR-014 §5).

Since slice WS-MV1 (ADR-035 K.2, K.3; the administrator's decision D140) I am the image's one ordered stream of code changes and the dependency registry:
- seq: I number what I publish — my published count, in acceptance order (§15.3) — and hand subscribers and dependents a copy of each record carrying its seq and its package (SystemChange >> published:package:; an extension method's package from its category, CodeRegistry >> packageOfChange:). The record's origin, writer and package say who made it and what it concerns.
- The ring: I keep the latest ringCapacity records (1 024) for replay. changesSince: aSeq answers { latest seq. the records after aSeq } — or { latest. nil. how many were missed } when aSeq is older than the ring —, and subscribeCountingGaps:since: subscribes a counting queue and replays onto it in one turn, the missed ones told by a gap mark, so that nothing published meanwhile is lost or repeated (the browser's changes.subscribe { since }). latestSeq answers the seq published last. Since the review of slice WS-MV1 (n3) the stream has a life, the run of the image it belongs to (life), which subscribeCountingGaps:since:life: compares with a page's: seq goes on from the saved image's in every run, so a since of another life is replayed as a gap and the whole ring. A counting queue keeps its last place for a gap mark (m1).
- The backstop: every change announces itself — the code-modification primitives' own selectors announce since WS-MV1, and their private methods do too when anything but the build's load step or the code-modifying classes sends them (Behavior isCodeModifyingCaller:, the primitives' own check) —, and I count the code-modification epoch's advances the records cover (SystemChange >> advances) against the epoch itself, from the moment something listens (base: a subscriber or a registration after none, or a new life of the image, whose epoch starts again at 0). The advances no record covers when a flush looks — a primitive method a program compiled under another name, which announces nothing — are published at that flush as a gap, a gap mark to every counting queue and every dependent (ServiceSubscribers >> addGap:, CodeRegistry >> addGap:), so that they read again. A record that arrives after its change by the time its process takes, past a flush — PackageManager's class sequence makes its advances before its one record —, shows as a gap first; when it comes, the advances it made before that flush are taken off the gap published rather than counted again (account:), so that a later change no record announces still shows at the next flush: more notices, never fewer, and never a silent change netted away.
- The registry (CodeRegistry; ADR-035 K.2, K5 (a)): register:for:base:implicit:, unregister:for:, releaseDependent:, registrationsOf: and, since slice WS-MV2, aspectsWithOwnersBeginning: (the browser's marks on what the MCP workspaces depend on) reach my turns, which keep the table of CodeAspect dependents (CodeAspect >> addDependent:), match every record I publish against it and deliver it as update:with:from: — after my subscribers, who stay dependents of every aspect.

Since slice WS-C8.1 I also remember, for every method change I publish, the epoch of the method's last change under { className. side. selector } — and since slice WS-MV2, for every record that replaces all the methods of a class (replacesMethods:: a new version, a removal, a definition under the name), its epoch under { className. nil. nil }, which counts as a change of each of them —: lastChangeEpochOf:side:selector: is a request that answers it (or nil) once every change notified before it has been handled — so it reflects every change announced before the request, whoever made it, through PackageManager or the direct path. PackageManager's staleness check of a save is that question (ADR-021 C.2: the method changed since the epoch the requester read it at).

Since slice WS-MV3b (ADR-035 K.4 item 6, WS-MV3's follow-ups) I also remember the writer of every class-level and global change under { name. nil. nil } — a class defined, changed in place, versioned or removed, a global bound or unbound (nameChangeKinds) —, so that a workspace's evaluation is refused, as at the method install point, when it would change a class or a global another writer changed last, or replace a class one of whose methods another writer changed last (conflictOfEvaluationForName:methods:, lastWritersOfName:methods:); and the writers actors carry: an actor an evaluation spawned registers its spawner's writer and workspace from its init turn (carry:origin:intoActor:, ChangeJournalCarrier), which ChangeJournal answers for its later turns (carriedOf:), the table weak in its actors, so that an idle actor nothing else reaches is reclaimed still (ADR-023 D.4), bounded and its terminated actors dropped (carriedLimit)."
Class {
	#name : #SystemChangeNotifier,
	#superclass : #IdentityObject,
	#instVars : [ 'subscribers', 'published', 'methodChanges', 'methodWriters', 'ring', 'ringCapacity', 'registry', 'base', 'covered', 'life', 'checkEpoch', 'lastEpoch', 'gapped', 'carried' ],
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
	"Hand aSystemChange to the service (a one-way #changed:) after a code modification
	succeeded; answers aSystemChange. Nothing happens while the service is not active."
	self isActive ifFalse: [ ^ aSystemChange ].
	Service send: #changed: with: aSystemChange.
	^ aSystemChange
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
	has room (slice WS-MC1a); 0 while the service is not active."
	self isActive ifFalse: [ ^ 0 ].
	^ (Service request: #flush) value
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
	self isActive ifFalse: [ ^ { 0. #() } asReadOnlyCopy ].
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
	self isActive ifFalse: [ ^ #() ].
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
	self isActive ifFalse: [ ^ #() ].
	^ (Service request: #aspectsWithOwnersBeginning: with: aPrefix asString) value
]

{ #category : #querying }
SystemChangeNotifier class >> lastWriterOf: aClassName side: aSide selector: aSelector [
	"The writer word of the last change the service published for the method aSelector on the side aSide of the class aClassName names — 'workspace w…', 'browser session 3', 'evaluation in …' —, or nil; a request, answered once every change notified before it has been handled (the review of slice WS-MV3, M1). nil while the service is not active."
	self isActive ifFalse: [ ^ nil ].
	^ (Service request: #lastWriterOf:side:selector: withArguments: (Array with: aClassName asSymbol with: aSide with: aSelector asSymbol)) value
]

{ #category : #querying }
SystemChangeNotifier class >> conflictOfEvaluationIn: aBehavior selector: aSymbol [
	"Why a workspace's evaluation or test run may not install or remove aBehavior >> aSymbol, or nil (ADR-035 K.4 item 6; the review of slice WS-MV3, M1): the current writer is 'evaluation in workspace w…' and the method's latest change was another writer's — not this workspace's, not the endpoint's own (mcp, tools), not a recovery's or an unnamed one. A browser tab's evaluation, the tools, the build's load and a recovery pass."
	| session last side className |
	"Inside a transaction the install itself is refused before any effect (TransactionEffectError)."
	Transaction isActive ifTrue: [ ^ nil ].
	ChangeJournal isWorkspaceEvaluation ifFalse: [ ^ nil ].
	session := self sessionOfEvaluation.
	side := aBehavior isMeta ifTrue: [ #class ] ifFalse: [ #instance ].
	className := aBehavior instanceSide name.
	last := self lastWriterOf: className side: side selector: aSymbol.
	(self isAnotherWriter: last than: session) ifFalse: [ ^ nil ].
	^ className asString, (side == #class ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', aSymbol asString, ' was changed last by ', last, ': an evaluation does not replace another writer''s version. Read it (method_source) and save it with save_method on that base, which asks the user'
]

{ #category : #querying }
SystemChangeNotifier class >> nameChangeKinds [
	"The kinds of record that change what a name is bound to, whose writer I remember under the name (slice WS-MV3b): a class defined, changed in place, versioned or removed, a global bound or unbound (#globalBound). A declaration (#classDeclared) binds nothing."
	^ #(#classDefined #classChanged #classVersioned #classRemoved #globalBound)
]

{ #category : #querying }
SystemChangeNotifier class >> carriedLimit [
	"How many actors' carried writers I keep before I drop those of terminated actors (slice WS-MV3b)."
	^ 256
]

{ #category : #querying }
SystemChangeNotifier class >> lastWritersOfName: aName methods: aBoolean [
	"A request: { what. writer } for the latest class-level or global change of aName — and with aBoolean for the latest change of each method of the class it names, both sides —, each what a text naming it ('Shape', 'Shape class >> area'); the name's first. Answered once every change notified before it has been handled (slice WS-MV3b). Empty while the service is not active."
	self isActive ifFalse: [ ^ #() ].
	^ (Service request: #lastWritersOfName:methods: with: aName asSymbol with: aBoolean == true) value collect: [ :each |
		{ (each at: 2) isNil
			ifTrue: [ (each at: 1) asString ]
			ifFalse: [ (each at: 1) asString, ((each at: 2) == #class ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', (each at: 3) asString ].
		  each at: 4 } ]
]

{ #category : #querying }
SystemChangeNotifier class >> conflictOfEvaluationForName: aName methods: aBoolean [
	"Why a workspace's evaluation or test run may not change what aName is bound to — bind, rebind or unbind the name, change the class in place, declare or bind a new version of it —, or nil (slice WS-MV3b; ADR-035 K.4 item 6, WS-MV3's follow-up 1; as conflictOfEvaluationIn:selector: for a method): the current writer is 'evaluation in workspace w…' and the latest class-level or global change of aName — and, with aBoolean, for a change that replaces the class bound to it with its methods (a new version, a removal, a rebinding), the latest change of any of its methods — was another writer's: not this workspace's, not the endpoint's own (mcp, tools), not a recovery's or an unnamed writer's. A browser tab's evaluation, the tools, the build's load and a recovery pass."
	| session |
	Transaction isActive ifTrue: [ ^ nil ].
	ChangeJournal isWorkspaceEvaluation ifFalse: [ ^ nil ].
	session := self sessionOfEvaluation.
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
	"Whether the change aWriterOrNil made counts as another writer's for an evaluation of the session aSession: a session's word other than aSession's, the endpoint's own (mcp, tools), a recovery's and an unnamed one excepted."
	| word |
	word := SystemChange sessionWordOf: aWriterOrNil.
	^ (word isNil or: [ word = aSession or: [ #('mcp' 'tools') includes: word ] ]) not
]

{ #category : #carrying }
SystemChangeNotifier class >> carry: aWriter origin: anOriginOrNil intoActor: anActorReference [
	"A one-way message: the actor anActorReference — spawned by an evaluation, its init turn running — carries the evaluation's writer aWriter and its workspace anOriginOrNil into every later turn (slice WS-MV3b; ChangeJournalCarrier): accepted before any later turn of that actor starts, so that its carriedOf: request finds it. Nothing while the service is not active."
	self isActive ifFalse: [ ^ self ].
	Service send: #carry:origin:intoActor: withArguments: (Array with: aWriter with: anOriginOrNil with: anActorReference)
]

{ #category : #carrying }
SystemChangeNotifier class >> carriedOf: anActorReference [
	"A request: { writer. origin } the actor anActorReference carries from the evaluation that spawned it, or nil — the change journal's writer and origin of its turns that bind none (ChangeJournal writer, origin; slice WS-MV3b). nil while the service is not active, and in its own turns."
	self isActive ifFalse: [ ^ nil ].
	^ (Service request: #carriedOf: with: anActorReference) value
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
	carried := WeakIdentityKeyDictionary new.
	self rebase
]

{ #category : #initialization }
SystemChangeNotifier >> ringCapacity: anInteger [
	"Keep anInteger records for replay (the tests make a notifier of their own, used as a plain object, with a small ring)."
	ringCapacity := anInteger.
	[ ring size > ringCapacity ] whileTrue: [ ring removeFirst ]
]

{ #category : #notifying }
SystemChangeNotifier >> changed: aSystemChange [
	"A turn of the service: count the epochs the record covers (the backstop), number it and name
	its package (published:package:), keep it in the ring lightened — no code object, so that
	stage C's re-form reclaims what it replaced (SystemChange >> lightened:) —, remember a method
	change's epoch under its method, then offer it to every subscriber and deliver it, light, to
	the dependents of the aspects it touches."
	| change light |
	self account: aSystemChange.
	published := published + 1.
	change := aSystemChange published: published package: (registry packageOfChange: aSystemChange).
	light := change lightened: (CodeAspect aspectsTouchedBy: change packageOf: [ :category | registry packageOfCategory: category ]).
	ring addLast: light.
	ring size > ringCapacity ifTrue: [ ring removeFirst ].
	change isMethodChange ifTrue: [
		methodChanges
			at: { change className. change side. change selector }
			put: change epoch.
		methodWriters
			at: { change className. change side. change selector }
			put: change writer ].
	(self class replacesMethods: change) ifTrue: [
		methodChanges
			at: { change className. nil. nil }
			put: change epoch ].
	(self class nameChangeKinds includes: change kind) ifTrue: [
		methodWriters
			at: { change className. nil. nil }
			put: change writer ].
	registry notePackagesOf: change.
	subscribers publish: change.
	registry deliver: change light: light
]

{ #category : #backstop }
SystemChangeNotifier >> epochNow [
	"The code-modification epoch now; a fall below the last one read is a new life of the image, whose epoch starts again at 0: the count starts again with it."
	| now |
	now := RuntimeDiagnostics codeModificationEpoch.
	(lastEpoch notNil and: [ now < lastEpoch ]) ifTrue: [
		base := 0.
		covered := 0.
		gapped := 0.
		checkEpoch := 0 ].
	lastEpoch := now.
	^ now
]

{ #category : #backstop }
SystemChangeNotifier >> rebase [
	"Count the epoch's advances from now on (something listens again after nothing did)."
	base := RuntimeDiagnostics codeModificationEpoch.
	lastEpoch := base.
	covered := 0.
	gapped := 0.
	checkEpoch := base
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
	"Count the advances aSystemChange covers — less those a gap already published counted, when the record comes late: its epoch before older than the last check's, at most the advances it made before that check (the re-check of slice WS-MV1's review: a flush inside PackageManager's class sequence, whose advances come before its one record, published them as a gap, and counting them again would let a later change no record announces net to nothing at the gate's flush)."
	| since var take |
	self epochNow.
	since := aSystemChange since ifNil: [ aSystemChange epoch - aSystemChange advances ].
	take := 0.
	((gapped ifNil: [ 0 ]) > 0 and: [ since < checkEpoch ]) ifTrue: [
		take := (aSystemChange advances min: gapped) min: checkEpoch - since.
		gapped := gapped - take ].
	covered := covered + aSystemChange advances - take
]

{ #category : #backstop }
SystemChangeNotifier >> checkUnannounced [
	"At a flush: the epoch's advances since the base that no record covers are changes that announced nothing — published as a gap at once, at the first flush that sees them (the review of slice WS-MV1, M1: a gate's one flush must see them) —; a record that arrives later, its process held between its primitive and its record, is counted then, the count clamped, never subtracted. Answers the gap published, 0 when none."
	| now shortfall |
	now := self epochNow.
	shortfall := now - base - covered.
	shortfall > 0 ifTrue: [
		covered := covered + shortfall.
		gapped := (gapped ifNil: [ 0 ]) + shortfall.
		subscribers addGap: shortfall.
		registry addGap: shortfall ].
	shortfall < 0 ifTrue: [ covered := now - base ].
	checkEpoch := now.
	^ shortfall max: 0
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
	since := aSeq isInteger ifTrue: [ aSeq max: 0 ] ifFalse: [ 0 ].
	since >= published ifTrue: [ ^ { published. #() } asReadOnlyCopy ].
	oldest := ring isEmpty ifTrue: [ published + 1 ] ifFalse: [ ring first seq ].
	since < (oldest - 1) ifTrue: [ ^ { published. nil. oldest - 1 - since } asReadOnlyCopy ].
	^ { published. (ring select: [ :each | each seq > since ]) asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #stream }
SystemChangeNotifier >> subscribeCountingGaps: aQueueReference since: aSeqOrNil life: aLifeOrNil [
	"A request (the class side's): subscribe and replay in one turn — a since of another life than this one (n3) replays the whole ring after a gap mark of at least one, so that the page reads its views again —; answers { latest seq. life }."
	| latest |
	self isListened ifFalse: [ self rebase ].
	(aSeqOrNil isInteger and: [ aLifeOrNil notNil and: [ aLifeOrNil ~= self life ] ])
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
	self isListened ifFalse: [ self rebase ].
	aSeqOrNil isInteger ifFalse: [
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
	"A turn: the registration (CodeRegistry), from now on counted by the backstop if nothing listened before."
	self isListened ifFalse: [ self rebase ].
	registry register: aCodeAspect for: aDependent base: aSeqOrNil implicit: aBoolean ring: ring latest: published
]

{ #category : #registry }
SystemChangeNotifier >> unregister: aCodeAspect for: aDependentOrOwner [
	registry unregister: aCodeAspect for: aDependentOrOwner
]

{ #category : #registry }
SystemChangeNotifier >> releaseDependent: aDependentOrOwner [
	registry release: aDependentOrOwner
]

{ #category : #registry }
SystemChangeNotifier >> registrationsOf: aDependentOrOwner [
	"A request: the owner's registrations counted by kind."
	^ registry registrationsOf: aDependentOrOwner
]

{ #category : #registry }
SystemChangeNotifier >> registrationOf: aCodeAspect for: aDependentOrOwner [
	"A request: { base. implicit } of a registration, or nil."
	^ registry registrationOf: aCodeAspect for: aDependentOrOwner
]

{ #category : #registry }
SystemChangeNotifier >> aspectsWithOwnersBeginning: aPrefix [
	"A request (the class side's)."
	^ registry aspectsWithOwnersBeginning: aPrefix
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
	"A request: the writer word of the last change published for the method, or nil (none, or no writer named)."
	^ methodWriters at: { aClassName. aSide. aSelector } ifAbsent: [ nil ]
]

{ #category : #querying }
SystemChangeNotifier >> lastWritersOfName: aName methods: aBoolean [
	"A request (the class side's): { name. side. selector. writer } — side and selector nil for the name's own — for the name's latest class-level or global change, then, with aBoolean, for each method of the class it names whose latest change named a writer; read-only, of values alone."
	| out |
	out := OrderedCollection new.
	(methodWriters at: { aName. nil. nil } ifAbsent: [ nil ]) ifNotNil: [ :writer | out add: { aName. nil. nil. writer } asReadOnlyCopy ].
	aBoolean ifTrue: [
		methodWriters keysAndValuesDo: [ :key :writer |
			((key at: 1) = aName and: [ (key at: 2) notNil and: [ writer notNil ] ]) ifTrue: [
				out add: { aName. key at: 2. key at: 3. writer } asReadOnlyCopy ] ] ].
	^ out asArray asReadOnlyCopy
]

{ #category : #carrying }
SystemChangeNotifier >> carry: aWriter origin: anOriginOrNil intoActor: anActorReference [
	"A turn of the service (the class side's): remember what anActorReference carries, the actor held weakly (a WeakIdentityKeyDictionary: an idle actor nothing else reaches is still reclaimed, ADR-023 D.4); past carriedLimit, the entries of terminated actors go first."
	(anActorReference isKindOf: ActorReference) ifFalse: [ ^ self ].
	carried isNil ifTrue: [ carried := WeakIdentityKeyDictionary new ].
	carried size >= self class carriedLimit ifTrue: [
		(carried keys select: [ :each | each isTerminated ]) do: [ :each | carried removeKey: each ifAbsent: [ nil ] ] ].
	carried at: anActorReference put: { aWriter. anOriginOrNil } asReadOnlyCopy
]

{ #category : #carrying }
SystemChangeNotifier >> carriedOf: anActorReference [
	"A request (the class side's): { writer. origin } anActorReference carries, or nil."
	carried isNil ifTrue: [ ^ nil ].
	^ carried at: anActorReference ifAbsent: [ nil ]
]

{ #category : #querying }
SystemChangeNotifier >> lastChangeOf: aClassName side: aSide selector: aSelector [
	"A request: the epoch of the last change published for the method, or nil — the method's own record's, or since slice WS-MV2 a later record that replaced every method of its class (replacesMethods:), whichever is later."
	| method class |
	method := methodChanges at: { aClassName. aSide. aSelector } ifAbsent: [ nil ].
	class := methodChanges at: { aClassName. nil. nil } ifAbsent: [ nil ].
	method isNil ifTrue: [ ^ class ].
	class isNil ifTrue: [ ^ method ].
	^ method max: class
]

{ #category : #notifying }
SystemChangeNotifier >> flush [
	"A request: how many changes have been published so far — the seq published last —; the backstop's check first (checkUnannounced), then the counting subscribers' and the dependents' pending gap marks are put."
	self checkUnannounced.
	subscribers flushGaps.
	registry flushGaps.
	^ published
]

{ #category : #subscribing }
SystemChangeNotifier >> subscribe: aSubscriber [
	self isListened ifFalse: [ self rebase ].
	subscribers add: aSubscriber
]

{ #category : #subscribing }
SystemChangeNotifier >> subscribeCountingGaps: aQueueReference [
	self isListened ifFalse: [ self rebase ].
	subscribers addCounting: aQueueReference
]

{ #category : #subscribing }
SystemChangeNotifier >> unsubscribe: aSubscriber [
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
