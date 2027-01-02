"I am one code modification as SystemChangeNotifier publishes it (ADR-014 §5; ADR-017 J): an immutable value of Symbols, an Integer, a Boolean, a String and, for an installation, the installed method, so I cross into every subscriber — an actor or a SharedQueue — as data (ADR-016 §2).

- kind: #methodAdded, #methodChanged (a method replaced under its selector), #methodRemoved, #classDeclared (a value class declared at run time, ValueClass named:...) or #globalBound (Smalltalk at:put:, ADR-014 §3); and, since slice M7.0, the kinds of M7's code-modification path (ADR-021 C.7), each published by the slice that builds its change: #classDefined (a class defined at run time through PackageManager, C.3; WS-C8.2), #classChanged (an ordinary header change in place — comment, category, package, an added class-side variable —, C.4; WS-C8.2), #classVersioned (a new version of a class, C.5: className the name, epoch the epoch after the rebind; WS-C8.2), #classRemoved (Smalltalk removeKey:, C.6; WS-C8.2), #packageDefined and #packageRemoved (the manager's registry, C.6; WS-C8.1), and since slice WS-K42 #packageChanged (a package's record — its requirements, its comment — redefined in place, as #classChanged is a header's change; ADR-035 K.4 item 3) — SystemChange kinds lists all twelve. PackageManager publishes the package kinds since slice WS-C8.1 and #classDefined, #classChanged and #classVersioned since slice WS-C8.2, and Smalltalk removeKey: #classRemoved (#globalBound when the removed global is no class); every subscriber keeps receiving the five existing kinds unchanged, and the browser subscribes to all of them through code.subscribe (WS-E8.1);
- className: the name of the class whose method dictionary or definition changed — for a class-side method the name of its instance side; since slice WS-K43 the name it was defined under (Behavior nameOf:), never what a class-side name answers — or, for #globalBound, the global's name, for a package kind the package's name;
- side: #instance or #class for a method change, nil otherwise;
- selector: the method's selector, nil otherwise;
- epoch: the code-modification epoch of §28.3 (RuntimeDiagnostics codeModificationEpoch) read just after the change succeeded — the changes one process makes carry increasing epochs.

- method (since slice WS-MC1a; ADR-035 J.9, J.3): for #methodAdded and #methodChanged the CompiledMethod the installation installed, nil otherwise — so that a reader takes the installed method's source from the record itself, never from a lookup a later change could overtake (the change journal's entries of the methods evaluations installed, F.3);
- origin (since slice WS-MC1a; ADR-035 C.4, J.3): the handle of the MCP workspace on whose behalf the change was made — ChangeJournal origin, the dynamic binding a workspace's evaluation and PackageManager's turn for a workspace's request establish —, nil otherwise (a browser tab, a test, the boot);
- tools (since slice WS-MC1a; ADR-035 F.3): true when PackageManager's turn made the change for a tool's request (apply:origin:filesFollow:ifRefused:, which the browser's and the MCP endpoint's sessions send) — the changes the sources writer follows —, false for the direct path (an evaluation's addSelector:withMethod:, Smalltalk at:put:, ValueClass named:...) and for any other apply, an evaluation's own PackageManager apply: among them, whose changes no file receives.

Since slice WS-MV1 (ADR-035 K.2, K.3; the administrator's decision D140) the stream's fields:
- seq: the notifier's number of the change, its published count in acceptance order (§15.3) — nil until SystemChangeNotifier published the record, which then hands its subscribers and dependents a copy carrying it (published:package:);
- package: the package the change concerns — an installed or removed method's extension package when its category names one (*Package or *Package-protocol, the longest package name the notifier knows that fits), else its class's; a class change's class's; a package change's package — or nil (a global; a class with none);
- writer: who made the change, in the change journal's words (ChangeJournal writer, the dynamic binding the parties establish, as origin is): 'workspace w…' for an MCP workspace's tool request, 'browser session 3' for a browser tab's, 'mcp' for the endpoint's own, 'evaluation in workspace w…' or 'evaluation in browser session 3' for what an evaluation or a test run changed, 'evaluation' for one no session ran, 'recovery' for what a recovery installed again, later 'disk' (K.8) — nil where nobody said (the boot, a test) —; sessionWord is its session part, which a dependent's owner is compared with (isMadeBy:); since slice WS-MV7 (D144) writerNameOf:clients: names the writer the conflict checks compare — an MCP workspace's Claude Code session, every browser tab the browser —, and since slice WS-MV8 (D146) the one writer name of all of one's Claude Code sessions where the endpoint was given one;
- previousSource, previousCategory and previousNames: for #methodChanged and #methodRemoved what the replaced or removed method was — its source, a fresh copy, its category, and the names its literal frame (its blocks' included) holds, { selectors. class names } — read as the record is built, never the method itself, so that the dependency registry matches the senders and references lists that listed it and the protocol it left, and nothing a record holds keeps replaced code alive (the batch check of slice WS-MV1: stage C's re-form, ADR-033, reclaims a replaced method once nothing holds it); nil otherwise;
- since and advances: the code-modification epoch read before the change's first primitive (nil when not read) and how many times the change advanced the epoch — 1 for one primitive, a class definition's or new version's primDefine:, installations and primBind together, 0 for a package change —, which the notifier counts against the epoch so that a change through a private primitive method, which announces nothing, shows as a gap (the backstop of ADR-035 K.2).

Since the review of slice WS-MV1 (m2, m3):
- lists: for a class's definition, declaration, new version or removal the implementors, senders and references lists (CodeAspects) of the methods it added, replaced or removed — the new class's, a new version's replaced one's, a removal's removed one's —, read as the record is built (CodeAspect class >> listsOfMethodsOf:do:), never the classes themselves; nil otherwise, which lists answers as an empty Array (the review of slice WS-MV1, m2);
- properties: for #classChanged the header properties that changed, in PackageManager classifiedProperties' words (#instanceVariables where the variables of the objects that exist changed with the class, §28.3; #comment; ...: of each class of a layout change its own, Behavior primReshape:), a read-only Array, nil where the maker did not say;
- mark: #rewritten for a method that nobody typed: a variable of its class got another name, which came into its source in the same change (§28.3, D274; isRewritten). The writer is who made that change; whoever wrote the method last stays its last writer. A record of a file on disk has marks of its own, below;
- newMethods: for #classDefined, #classVersioned and #classChanged the methods that came along with the class, { side. selector } each, with the name of its class as a third where that is one below it, a read-only Array, nil otherwise: whoever made the change wrote them, and is their last writer from then on, as if each had been saved by itself. A method that a new version only takes over from the old one isn't among them. One that nobody typed, for a variable's new name came into it, has #rewritten as a fourth, and stays whose it was. A class stays one change, however many methods come with it; whoever listens to one of them by itself is told of that method (asChangeOf:);
- time: when the change was made, the wall clock's milliseconds read as the record is built (SystemChange clockMillis, the clockWallMillis primitive SystemClock wraps in Web-Server), nil where the host serves no clock — K.4's when. It is no part of my equality (#equalityKey), nor of any output the reference executor's runs compare.

Since slice WS-MV5 (ADR-035 K.8; the administrator's decision D140, K7 (a)) a record may tell of a file on disk instead: #methodOnDisk, #classOnDisk and #packageOnDisk (SystemChange diskKinds; onDisk:className:side:selector:package:source:category:imageSource:) — a method's chunk, a class's header or a package's record in the sources root differs from the image and from what the image last read or wrote there (a hand edit, a checkout, Claude Code's own Edit of a Tonel file, another process). The image did not change: the writer is 'disk', the epoch now's, no advance, source and category the disk's version (nil for a target removed on disk) and previousSource the image's. SourcesWriter's poll publishes one per version, so that the dependency registry notifies every workspace and view that registered the target (isOnDisk; no method change: the notifier keeps no method epoch or writer for it, and the change journal records nothing). Since slice WS-K45b such a record may carry a mark (mark, diskMarks; onDisk:…mark:): #returned — the file is back at its base, what the image last read or wrote there, and the change on disk announced before is gone (isReturned) —, or #unread — the poll could not read the file, whose change nothing takes in (isUnread).

A record the notifier keeps — its ring, a dependent's notice — is lightened (lightened:; the batch check of slice WS-MV1): method nil, and instead source and category, the installed method's, the source a fresh copy — never the method's own String, which the frozen code region holds with it — and touched, the aspects it touched (CodeAspect class >> aspectsTouchedBy:packageOf:), which the registry matches the ring's records by. sourceText and categoryName answer them for a full record and a light one alike. A subscriber's record keeps the installed method (the change journal's #installed entry takes its source from it), and its queue is drained as the change happens.

{ className. side. selector } is the browser's addressing of a method (code.source), so a tool that subscribes can refresh exactly what changed. The code-modification methods (System's extensions of Behavior and ValueClass, SystemDictionary >> at:put:) build me after their primitive succeeded and hand me to SystemChangeNotifier notify:. Holding a CompiledMethod (a protocol object, admissible at every boundary) I am no longer reference-free when method is set, so a subscriber's queue validates that one slot as I cross."
Class {
	#name : #SystemChange,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #className, #side, #selector, #epoch, #method, #origin, #tools, #seq, #package, #writer, #since, #advances, #lists, #time, #source, #category, #previousSource, #previousCategory, #previousNames, #touched, #mark, #properties, #newMethods ],
	#equalityKey : [ #kind, #className, #side, #selector, #epoch, #method, #origin, #tools, #seq, #package, #writer, #since, #advances, #lists, #source, #category, #previousSource, #previousCategory, #previousNames, #touched, #mark, #properties, #newMethods ],
	#category : 'System'
}

{ #category : #accessing }
SystemChange class >> sessionWordOf: aWriterOrNil [
	"The session part of a writer word — 'workspace w…', 'browser session 3', 'mcp' —, an evaluation's included ('evaluation in browser session 3' is browser session 3's), or nil for none, 'evaluation' and 'recovery' (slice WS-MV1; the review of slice WS-MV3, M1, which asks it of a method's last writer)."
	| prefix |
	(aWriterOrNil isKindOf: String) ifFalse: [ ^ nil ].
	prefix := 'evaluation in '.
	(aWriterOrNil beginsWith: prefix) ifTrue: [ ^ aWriterOrNil copyFrom: prefix size + 1 to: aWriterOrNil size ].
	(aWriterOrNil = 'evaluation' or: [ aWriterOrNil = 'recovery' ]) ifTrue: [ ^ nil ].
	^ aWriterOrNil
]

{ #category : #accessing }
SystemChange class >> writerNameOf: aWriterOrNil clients: aDictionaryOrNil [
	"The writer a writer word names as the conflict check compares writers (the administrator's decision D144; slice WS-MV7): its session part (sessionWordOf:), but an MCP workspace's — 'workspace w…' — is the Claude Code session that opened it, 'Claude Code session' and its id, when aDictionaryOrNil (session word → client) names one, so that every workspace of one session, and the same session after a restart, is one writer; a browser tab's — 'browser session 3' — is 'browser', every tab of the page one writer; any other the session word itself ('disk', 'image', 'mcp'); nil for none, 'evaluation' and 'recovery'. Since slice WS-MV8 (the administrator's decision D146) a client that is no session id is the one writer name the endpoint was given for all of one's Claude Code sessions (manytalk mcp --writer, the plugin's writer option): 'Claude Code' and the name, every workspace any session opened under it one writer."
	| word client |
	word := self sessionWordOf: aWriterOrNil.
	word isNil ifTrue: [ ^ nil ].
	(word beginsWith: 'browser session ') ifTrue: [ ^ 'browser' ].
	(word beginsWith: 'workspace ') ifFalse: [ ^ word ].
	client := aDictionaryOrNil isNil ifTrue: [ nil ] ifFalse: [ aDictionaryOrNil at: word ifAbsent: [ nil ] ].
	client isNil ifTrue: [ ^ word ].
	(self isSessionId: client) ifFalse: [ ^ 'Claude Code ', client ].
	^ 'Claude Code session ', client
]

{ #category : #accessing }
SystemChange class >> isSessionId: aString [
	"Whether aString has a Claude Code session id's shape, a UUID: 36 characters, hexadecimal digits in groups of 8, 4, 4, 4 and 12 between hyphens (the review of slice WS-MV7, n1; here since slice WS-MV8, which tells a session's client from a writer name by it, D146: a writer name never has the shape, manytalk mcp --writer refusing it)."
	(aString isKindOf: String) ifFalse: [ ^ false ].
	aString size = 36 ifFalse: [ ^ false ].
	^ (1 to: 36) allSatisfy: [ :i |
		(#(9 14 19 24) includes: i)
			ifTrue: [ (aString at: i) = $- ]
			ifFalse: [ '0123456789abcdefABCDEF' includes: (aString at: i) ] ]
]

{ #category : #accessing }
SystemChange class >> workspaceEvaluationSessionOf: aWriterOrNil [
	"The session of a workspace's evaluation's writer word — 'workspace w…' of 'evaluation in workspace w…' — or nil for any other (the second review of slice WS-MV3b)."
	| prefix |
	(self isPlainName: aWriterOrNil) ifFalse: [ ^ nil ].
	prefix := 'evaluation in workspace '.
	(aWriterOrNil notNil and: [ aWriterOrNil beginsWith: prefix ]) ifFalse: [ ^ nil ].
	^ aWriterOrNil copyFrom: 'evaluation in ' size + 1 to: aWriterOrNil size
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch [
	"The change with the five fields of ADR-014 §5 given, no method, and the origin and the writer of the process that builds it (kind:className:side:selector:epoch:method:)."
	^ self kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch method: nil
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch method: aCompiledMethodOrNil [
	"The change with the method an installation installed (ADR-035 J.9) — nil for any other change —, its origin the workspace handle ChangeJournal origin answers in the building process and tools whether that process applies a tool's change in PackageManager's turn (ChangeJournal isThroughTools; slice WS-MC1a); its writer ChangeJournal writer (slice WS-MV1), no package, previous method or epoch before, and the advances its kind makes alone (advancesOf:)."
	^ self kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch method: aCompiledMethodOrNil replacing: nil package: nil since: nil advances: (self advancesOf: aKind)
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch method: aCompiledMethodOrNil replacing: aPreviousOrNil package: aPackageOrNil since: anEpochOrNil advances: anInteger [
	"Every field but seq, which the notifier sets as it publishes (published:package:): the origin, tools and the writer of the building process (ChangeJournal origin, isThroughTools, writer), what aPreviousOrNil, the method replaced or removed, was — never the method itself (the class comment) — and the time."
	| names |
	names := aPreviousOrNil isNil ifTrue: [ nil ] ifFalse: [
		{ (CodeAspect selectorsNamedBy: aPreviousOrNil) asArray asReadOnlyCopy. (CodeAspect classesReferredToBy: aPreviousOrNil) asArray asReadOnlyCopy } asReadOnlyCopy ].
	^ self basicNew
		setKind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch;
		setMethod: aCompiledMethodOrNil origin: ChangeJournal origin tools: ChangeJournal isThroughTools;
		setSeq: nil package: aPackageOrNil writer: ChangeJournal writer since: anEpochOrNil advances: anInteger;
		setLists: nil time: self clockMillis;
		setSource: nil category: nil
			previousSource: (aPreviousOrNil isNil ifTrue: [ nil ] ifFalse: [ self freshText: aPreviousOrNil sourceCode ])
			previousCategory: (aPreviousOrNil isNil ifTrue: [ nil ] ifFalse: [ aPreviousOrNil category ifNotNil: [ :each | each asSymbol ] ])
			previousNames: names
			touched: nil;
		complete
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind ofClass: aClass replacing: anOldClassOrNil since: anEpochOrNil advances: anInteger [
	"A change of the whole class aClass named after it, its package the class's, its lists those of the methods of the class — and of anOldClassOrNil, the version a new version replaced — for the kinds that add, replace or remove methods (#classDeclared, #classDefined, #classVersioned, #classRemoved; the review of slice WS-MV1, m2), read now, never the classes themselves; the epoch is read now."
	^ self kind: aKind ofClass: aClass named: (Behavior nameOf: aClass) asSymbol replacing: anOldClassOrNil since: anEpochOrNil advances: anInteger
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind ofClass: aClass named: aSymbol replacing: anOldClassOrNil since: anEpochOrNil advances: anInteger [
	"As kind:ofClass:replacing:since:advances:, under the name aSymbol (a removal names the name the class had)."
	| change lists |
	change := self
		kind: aKind
		className: aSymbol
		side: nil
		selector: nil
		epoch: RuntimeDiagnostics codeModificationEpoch
		method: nil
		replacing: nil
		package: (Behavior packageOf: aClass)
		since: anEpochOrNil
		advances: anInteger.
	(#(#classDeclared #classDefined #classVersioned #classRemoved) includes: aKind) ifFalse: [ ^ change ].
	lists := OrderedCollection new.
	CodeAspect
		listsOfMethodsOf: (anOldClassOrNil == nil ifTrue: [ { aClass } ] ifFalse: [ { aClass. anOldClassOrNil } ])
		do: [ :aspect | (lists includes: aspect) ifFalse: [ lists add: aspect ] ].
	^ change withLists: lists asArray asReadOnlyCopy
]

{ #category : #'instance creation' }
SystemChange class >> onDisk: aKind className: aName side: aSideOrNil selector: aSelectorOrNil package: aPackageOrNil source: aDiskTextOrNil category: aCategoryOrNil imageSource: anImageTextOrNil [
	"A file on disk that differs from the image (ADR-035 K.8; slice WS-MV5; the class comment): aKind one of diskKinds, aName the class — or for #packageOnDisk the package —, aSideOrNil and aSelectorOrNil a method's, aDiskTextOrNil the disk's version — a method's source, a class's header with its comment, a package's record; nil when the target was removed on disk —, aCategoryOrNil a method's category on disk, anImageTextOrNil the image's version or nil. The writer is 'disk', the epoch now's, no advance: the image did not change."
	^ self onDisk: aKind className: aName side: aSideOrNil selector: aSelectorOrNil package: aPackageOrNil source: aDiskTextOrNil category: aCategoryOrNil imageSource: anImageTextOrNil mark: nil
]

{ #category : #'instance creation' }
SystemChange class >> onDisk: aKind className: aName side: aSideOrNil selector: aSelectorOrNil package: aPackageOrNil source: aDiskTextOrNil category: aCategoryOrNil imageSource: anImageTextOrNil mark: aMarkOrNil [
	"As onDisk:className:side:selector:package:source:category:imageSource:, marked (slice WS-K45b; diskMarks): #returned the record of a file back at its base (SourcesWriter >> forgetReturned:) — the change on disk it was announced for is gone, the file holding what the image last read or wrote there again (isReturned) —; #unread one of a file the poll could not read — no Tonel, too large, no UTF-8 — whose change nothing takes in (isUnread); nil an ordinary change on disk; #many, #returnedOfMany and #unreadOfMany the three where many files changed at once (isOneOfMany). Another mark is none."
	| epoch |
	(self diskKinds includes: aKind) ifFalse: [ ^ InvalidArgument signal: 'a change on disk is one of ', self diskKinds printString ].
	epoch := RuntimeDiagnostics codeModificationEpoch.
	^ self basicNew
		setKind: aKind className: aName asSymbol side: (aSideOrNil ifNotNil: [ :side | side asSymbol ]) selector: (aSelectorOrNil ifNotNil: [ :selector | selector asSymbol ]) epoch: epoch;
		setMethod: nil origin: nil tools: false;
		setSeq: nil package: aPackageOrNil writer: 'disk' since: epoch advances: 0;
		setLists: nil time: self clockMillis;
		setSource: (self freshText: aDiskTextOrNil)
			category: (aCategoryOrNil ifNotNil: [ :category | category asSymbol ])
			previousSource: (self freshText: anImageTextOrNil)
			previousCategory: nil
			previousNames: nil
			touched: nil;
		setMark: (self diskMarkOf: aMarkOrNil);
		complete
]

{ #category : #accessing }
SystemChange class >> diskMarks [
	"The marks a record of a file on disk may carry (slice WS-K45b): #returned, #unread, and where many files changed at once #many,
	#returnedOfMany and #unreadOfMany. A method's has one of its own, #rewritten (markOf:)."
	^ #(#returned #unread #many #returnedOfMany #unreadOfMany)
]

{ #category : #accessing }
SystemChange class >> diskMarkOf: anObject [
	"anObject when it is one of diskMarks, by identity, else nil."
	^ self diskMarks detect: [ :each | each == anObject ] ifNone: [ nil ]
]

{ #category : #accessing }
SystemChange class >> markOf: anObject [
	"anObject when it is one of the marks that a record may carry, by identity, else nil: diskMarks, and
	#rewritten (isRewritten)."
	^ anObject == #rewritten ifTrue: [ #rewritten ] ifFalse: [ self diskMarkOf: anObject ]
]

{ #category : #accessing }
SystemChange class >> diskKinds [
	"The kinds of a record that tells of a file on disk (ADR-035 K.8; slice WS-MV5): a method's chunk, a class's header, a package's record differing from the image. No code modification: kinds leaves them out."
	^ #(#methodOnDisk #classOnDisk #packageOnDisk)
]

{ #category : #constants }
SystemChange class >> clockMillis [
	"The wall clock's milliseconds since 1970, a record's time (the review of slice WS-MV1, m3): the clockWallMillis primitive SystemClock wraps in Web-Server, which loads after me; nil where the host serves no clock."
	<primitive: #clockWallMillis>
	^ nil
]

{ #category : #'instance creation' }
SystemChange class >> installed: aCompiledMethod in: aBehavior selector: aSymbol replacing: aPreviousOrNil since: anEpoch [
	"An installation (Behavior >> primAddSelector:withMethod:; slice WS-MV1): #methodChanged when it replaced aPreviousOrNil, #methodAdded otherwise, naming both methods, its class's package (the notifier refines an extension method's), the epoch before and after, one advance."
	^ self installed: aCompiledMethod in: aBehavior selector: aSymbol replacing: aPreviousOrNil since: anEpoch advances: 1
]

{ #category : #'instance creation' }
SystemChange class >> installed: aCompiledMethod in: aBehavior selector: aSymbol replacing: aPreviousOrNil since: anEpoch advances: anInteger [
	"The same of an installation that advanced the epoch anInteger times: 0 for a method that came with a change of its class, whose record covers the advance."
	^ self
		kind: (aPreviousOrNil isNil ifTrue: [ #methodAdded ] ifFalse: [ #methodChanged ])
		className: (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asSymbol
		side: ((Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ])
		selector: aSymbol
		epoch: RuntimeDiagnostics codeModificationEpoch
		method: aCompiledMethod
		replacing: aPreviousOrNil
		package: (Behavior packageOf: aBehavior)
		since: anEpoch
		advances: anInteger
]

{ #category : #'instance creation' }
SystemChange class >> removed: aPreviousOrNil from: aBehavior selector: aSymbol since: anEpoch [
	"A removal (Behavior >> primRemoveSelector:; slice WS-MV1): #methodRemoved naming the method removed, its class's package, the epoch before and after, one advance."
	^ self
		kind: #methodRemoved
		className: (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asSymbol
		side: ((Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ])
		selector: aSymbol
		epoch: RuntimeDiagnostics codeModificationEpoch
		method: nil
		replacing: aPreviousOrNil
		package: (Behavior packageOf: aBehavior)
		since: anEpoch
		advances: 1
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind ofClass: aClass since: anEpochOrNil advances: anInteger [
	"A change of the whole class aClass — #classDeclared, #classDefined, #classChanged, #classVersioned — named after it, its package the class's (slice WS-MV1); the epoch is read now."
	^ self kind: aKind ofClass: aClass named: (Behavior nameOf: aClass) asSymbol replacing: nil since: anEpochOrNil advances: anInteger
]

{ #category : #'instance creation' }
SystemChange class >> changeOfClass: aClass properties: someSymbols lists: someAspects since: anEpochOrNil advances: anInteger [
	"A change of aClass in place, #classChanged, naming the header properties that changed and the query lists (CodeAspects) that it touched besides the class's own aspects."
	^ (self kind: #classChanged ofClass: aClass since: anEpochOrNil advances: anInteger)
		withProperties: someSymbols asArray asReadOnlyCopy
		lists: someAspects asArray asReadOnlyCopy
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind ofClass: aClass named: aSymbol since: anEpochOrNil advances: anInteger [
	"A change of the class aClass under the name aSymbol (a removal names the name it had), its package the class's; the epoch is read now."
	^ self kind: aKind ofClass: aClass named: aSymbol replacing: nil since: anEpochOrNil advances: anInteger
]

{ #category : #'instance creation' }
SystemChange class >> globalBound: aSymbol since: anEpochOrNil [
	"Smalltalk at: aSymbol put: … or removeKey: of a global that is no class (slice WS-MV1): one advance from anEpochOrNil; the epoch is read now."
	^ self
		kind: #globalBound
		className: aSymbol
		side: nil
		selector: nil
		epoch: RuntimeDiagnostics codeModificationEpoch
		method: nil
		replacing: nil
		package: nil
		since: anEpochOrNil
		advances: 1
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind package: aSymbol [
	"A package change, #packageDefined, #packageChanged or #packageRemoved (PackageManager), naming the package and advancing no epoch (slice WS-MV1; #packageChanged since slice WS-K42)."
	^ self
		kind: aKind
		className: aSymbol
		side: nil
		selector: nil
		epoch: RuntimeDiagnostics codeModificationEpoch
		method: nil
		replacing: nil
		package: aSymbol
		since: nil
		advances: 0
]

{ #category : #constants }
SystemChange class >> advancesOf: aKind [
	"How many times a change of aKind alone advances the code-modification epoch, when its maker does not say: 0 for a package change, 1 for every other (one primitive). PackageManager says how many its class definitions and new versions make (slice WS-MV1)."
	^ (#(#packageDefined #packageChanged #packageRemoved) includes: aKind) ifTrue: [ 0 ] ifFalse: [ 1 ]
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind behavior: aBehavior selector: aSelector method: aCompiledMethod [
	"An installation into aBehavior under aSelector (#methodAdded or #methodChanged) naming the installed method aCompiledMethod (ADR-035 J.9: the journal takes its source from the record); the epoch is read now."
	^ self
		kind: aKind
		className: (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asSymbol
		side: ((Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ])
		selector: aSelector
		epoch: RuntimeDiagnostics codeModificationEpoch
		method: aCompiledMethod
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind behavior: aBehavior selector: aSelectorOrNil [
	"A change of aBehavior (a class or a metaclass): a method change when aSelectorOrNil names the method, a class change otherwise; the epoch is read now."
	^ self
		kind: aKind
		className: (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asSymbol
		side: (aSelectorOrNil isNil ifTrue: [ nil ] ifFalse: [ (Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ] ])
		selector: aSelectorOrNil
		epoch: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #'instance creation' }
SystemChange class >> globalBound: aSymbol [
	"Smalltalk at: aSymbol put: ... rebound or created the global aSymbol; the epoch is read now."
	^ self kind: #globalBound named: aSymbol
]

{ #category : #'instance creation' }
SystemChange class >> kind: aKind named: aSymbol [
	"A change of the whole class, global or package aSymbol names (no side, no selector): one of
	the kinds that are not method changes — #globalBound, #classDeclared, and M7's #classDefined,
	#classChanged, #classVersioned, #classRemoved, #packageDefined, #packageChanged and
	#packageRemoved (ADR-021 C.7; #packageChanged since slice WS-K42). The epoch is read now,
	so build the change after the modification succeeded."
	^ self kind: aKind className: aSymbol side: nil selector: nil epoch: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #constants }
SystemChange class >> kinds [
	"Every kind a change may carry (the vocabulary of ADR-014 §5 and ADR-021 C.7): the three
	method kinds, #classDeclared and #globalBound, and the six kinds of M7's code-modification
	path, which their slices publish, with #packageChanged since slice WS-K42 (see the class
	comment)."
	^ #(#methodAdded #methodChanged #methodRemoved #classDeclared #globalBound #classDefined #classChanged #classVersioned #classRemoved #packageDefined #packageChanged #packageRemoved)
]

{ #category : #initialization }
SystemChange >> setKind: aKind className: aName side: aSide selector: aSelector epoch: anEpoch [
	kind := aKind.
	className := aName.
	side := aSide.
	selector := aSelector.
	epoch := anEpoch
]

{ #category : #initialization }
SystemChange >> setMethod: aCompiledMethodOrNil origin: anOriginOrNil tools: aBoolean [
	method := aCompiledMethodOrNil.
	origin := anOriginOrNil.
	tools := aBoolean == true
]

{ #category : #initialization }
SystemChange >> setSeq: aSeqOrNil package: aPackageOrNil writer: aWriterOrNil since: anEpochOrNil advances: anInteger [
	seq := aSeqOrNil.
	package := aPackageOrNil isNil ifTrue: [ nil ] ifFalse: [ aPackageOrNil asSymbol ].
	writer := aWriterOrNil.
	since := anEpochOrNil.
	advances := anInteger
]

{ #category : #initialization }
SystemChange >> setLists: someAspectsOrNil time: aTimeOrNil [
	lists := someAspectsOrNil.
	time := aTimeOrNil
]

{ #category : #copying }
SystemChange >> published: aSeq package: aPackageOrNil [
	"A copy of me numbered aSeq, concerning aPackageOrNil: what SystemChangeNotifier hands its subscribers and dependents as it publishes me (slice WS-MV1; ADR-035 K.3). A SystemChange itself, never my class's basicNew: the notifier copies only records of my own (plainRecordOf:), and no copy it makes is of a subclass, whose methods would run in a subscriber's process (the second review of slice WS-MV3b)."
	^ SystemChange basicNew
		setKind: kind className: className side: side selector: selector epoch: epoch;
		setMethod: method origin: origin tools: tools;
		setSeq: aSeq package: aPackageOrNil writer: writer since: since advances: advances;
		setLists: lists time: time;
		setSource: source category: category previousSource: previousSource previousCategory: previousCategory previousNames: previousNames touched: touched;
		setMark: mark;
		setProperties: properties;
		setNewMethods: newMethods;
		complete
]

{ #category : #copying }
SystemChange >> lightened: someTouchedAspects [
	"A copy of me holding no code object — no method — but the installed method's source, a fresh copy, and category, and someTouchedAspects, the aspects I touched (the class comment); a SystemChange itself, as published:package:'s."
	| light |
	light := SystemChange basicNew
		setKind: kind className: className side: side selector: selector epoch: epoch;
		setMethod: nil origin: origin tools: tools;
		setSeq: seq package: package writer: writer since: since advances: advances;
		setLists: lists time: time.
	light
		setSource: (source ifNil: [ self class freshText: self sourceText ])
		category: self categoryName
		previousSource: previousSource
		previousCategory: previousCategory
		previousNames: previousNames
		touched: someTouchedAspects asArray asReadOnlyCopy.
	light setMark: mark; setProperties: properties; setNewMethods: newMethods.
	^ light complete
]

{ #category : #initialization }
SystemChange >> setSource: aSourceOrNil category: aCategoryOrNil previousSource: aPreviousSourceOrNil previousCategory: aPreviousCategoryOrNil previousNames: someNamesOrNil touched: someAspectsOrNil [
	source := aSourceOrNil.
	category := aCategoryOrNil.
	previousSource := aPreviousSourceOrNil.
	previousCategory := aPreviousCategoryOrNil.
	previousNames := someNamesOrNil.
	touched := someAspectsOrNil
]

{ #category : #accessing }
SystemChange >> sourceText [
	"The installed method's source: the method's own, or a light record's copy; nil when there is none."
	source isNil ifFalse: [ ^ source ].
	^ method isNil ifTrue: [ nil ] ifFalse: [ method sourceCode ]
]

{ #category : #accessing }
SystemChange >> categoryName [
	"The installed method's category as a Symbol, or nil."
	category isNil ifFalse: [ ^ category ].
	^ (method isNil or: [ method category isNil ]) ifTrue: [ nil ] ifFalse: [ method category asSymbol ]
]

{ #category : #accessing }
SystemChange >> previousSourceText [
	"The replaced or removed method's source, or nil."
	^ previousSource
]

{ #category : #accessing }
SystemChange >> previousCategoryName [
	"The replaced or removed method's category as a Symbol, or nil."
	^ previousCategory
]

{ #category : #accessing }
SystemChange >> touched [
	"A light record's aspects, the ones it touched, or nil for a full record."
	^ touched
]

{ #category : #testing }
SystemChange >> isLight [
	"Whether I am a light record (lightened:), holding no code object."
	^ touched notNil
]

{ #category : #'plain data' }
SystemChange class >> classOf: anObject [
	"The class of anObject, read without a message to it (the objectClassOf primitive; the second review of slice WS-MV3b): what a record and its fields are is asked so, never of them, since an object of an evaluation's own class would run its methods in the asking process — the notifier's, a browser tab's session's —, where it could walk thisContext to that process's objects."
	<primitive: #objectClassOf>
	self primitiveFailed
]

{ #category : #'plain data' }
SystemChange class >> plain: anObject ifNot: aBlock [
	"anObject as plain, immutable data, or aBlock's value: nil, true, false, an Integer, a Character, a Symbol, a String (a fresh copy, freshText:), a CompiledMethod whose source and category are plain, an array literal or a read-only Array of plain data (answered as a read-only Array) and a CodeAspect of plain fields, three levels deep at most — each told by its class, read by classOf:, never by a message to it (the second review of slice WS-MV3b)."
	^ self plain: anObject depth: 3 ifNot: aBlock
]

{ #category : #'plain data' }
SystemChange class >> plain: anObject depth: anInteger ifNot: aBlock [
	"As plain:ifNot:, an Array's or a CodeAspect's elements at most anInteger levels down."
	| class |
	(anObject == nil or: [ anObject == true or: [ anObject == false ] ]) ifTrue: [ ^ anObject ].
	class := self classOf: anObject.
	(class == SmallInteger or: [ class == LargeInteger or: [ class == Character or: [ class == Symbol ] ] ]) ifTrue: [ ^ anObject ].
	class == String ifTrue: [ ^ self freshText: anObject ].
	class == CompiledMethod ifTrue: [
		((self isPlainName: anObject sourceCode) and: [ self isPlainName: anObject category ]) ifFalse: [ ^ aBlock value ].
		^ anObject ].
	anInteger > 0 ifFalse: [ ^ aBlock value ].
	class == CodeAspect ifTrue: [
		({ anObject kind. anObject className. anObject side. anObject selector. anObject package } allSatisfy: [ :each | self isPlainName: each ]) ifFalse: [ ^ aBlock value ].
		^ anObject ].
	((class == Array or: [ class == LiteralArray ]) and: [ anObject isReadOnly ]) ifFalse: [ ^ aBlock value ].
	^ (anObject collect: [ :each | self plain: each depth: anInteger - 1 ifNot: [ ^ aBlock value ] ]) asReadOnlyCopy
]

{ #category : #'plain data' }
SystemChange class >> plainText: anObject what: aDescription [
	"anObject as a String of its own when it is a String or a Symbol, told by its class without a message to it (classOf:), else a String that says what aDescription answered instead — 'the result''s printString answered a Foo, not a String' —, so that a user still sees something (slice WS-MV6: what crosses back as text into the endpoint's, the Transcript's or a tab's process, where a program's own class would run its methods)."
	| class name |
	class := self classOf: anObject.
	(class == String or: [ class == Symbol ]) ifTrue: [ ^ self freshText: anObject ].
	name := (Behavior nameOf: class) asString.
	^ aDescription, ' answered ', (('AEIOU' includes: name first) ifTrue: [ 'an ' ] ifFalse: [ 'a ' ]), name, ', not a String'
]

{ #category : #'plain data' }
SystemChange class >> isPlainData: anObject [
	"Whether anObject is plain data, each part told by its class without a message to it (classOf:; slice WS-MV6): nil, a Boolean, an Integer, a Character, a Symbol, a String, a ByteArray, or an Array or LiteralArray of such — read-only or not: a request's argument crosses as a copy —, at most six levels deep. What the services take of a request's arguments, where a part of a program's own class would run its methods in their turns."
	^ self isPlainData: anObject depth: 6
]

{ #category : #'plain data' }
SystemChange class >> isPlainData: anObject depth: anInteger [
	"As isPlainData:, an Array's elements at most anInteger levels down."
	| class |
	(anObject == nil or: [ anObject == true or: [ anObject == false ] ]) ifTrue: [ ^ true ].
	class := self classOf: anObject.
	(class == SmallInteger or: [ class == LargeInteger or: [ class == Character or: [ class == Symbol or: [ class == String or: [ class == ByteArray ] ] ] ] ]) ifTrue: [ ^ true ].
	((class == Array or: [ class == LiteralArray ]) and: [ anInteger > 0 ]) ifFalse: [ ^ false ].
	^ anObject allSatisfy: [ :each | self isPlainData: each depth: anInteger - 1 ]
]

{ #category : #'plain data' }
SystemChange class >> isArray: anObject [
	"Whether anObject is an Array or an array literal (LiteralArray; ADR-042), told by its class without a message to it (classOf:)."
	| class |
	class := self classOf: anObject.
	^ class == Array or: [ class == LiteralArray ]
]

{ #category : #'plain data' }
SystemChange class >> isPlainText: anObject [
	"Whether anObject is a String or a Symbol, told by its class (classOf:; slice WS-MV6)."
	| class |
	class := self classOf: anObject.
	^ class == String or: [ class == Symbol ]
]

{ #category : #'plain data' }
SystemChange class >> isPlainName: anObject [
	"Whether anObject is nil, a Symbol or a String, told by its class (classOf:)."
	| class |
	anObject == nil ifTrue: [ ^ true ].
	class := self classOf: anObject.
	^ class == Symbol or: [ class == String ]
]

{ #category : #'plain data' }
SystemChange class >> plainRecordOf: aRecord [
	"aRecord as a record of my own — a SystemChange itself, never a subclass's instance, each field plain data (plain:ifNot:) — or nil when it is anything else: what SystemChangeNotifier's service takes, in its own turn (the second review of slice WS-MV3b)."
	(self classOf: aRecord) == SystemChange ifFalse: [ ^ nil ].
	^ aRecord plainCopyWriter: aRecord writer origin: aRecord origin tools: aRecord isThroughTools ifNot: [ nil ]
]

{ #category : #'plain data' }
SystemChange class >> plainRecordOf: aRecord writer: aWriterOrNil origin: anOriginOrNil tools: aBoolean [
	"As plainRecordOf:, its writer, origin and tools those given — the notifying process's own (SystemChangeNotifier class >> notify:), which a record the kernel built carries already, so that a record a program made names no writer but its maker."
	(self classOf: aRecord) == SystemChange ifFalse: [ ^ nil ].
	^ aRecord plainCopyWriter: aWriterOrNil origin: anOriginOrNil tools: aBoolean ifNot: [ nil ]
]

{ #category : #'plain data' }
SystemChange >> plainCopyWriter: aWriterOrNil origin: anOriginOrNil tools: aBoolean ifNot: aBlock [
	"A SystemChange of my fields as plain data (SystemChange class >> plain:ifNot:), its kind and side mine only when they are the vocabulary's own (kinds and diskKinds, #instance, #class, nil; by identity), named aWriterOrNil, anOriginOrNil and tools aBoolean; aBlock's value when any field is anything else. Sent only to a record whose class classOf: told, so that only my own methods run."
	| plain theKind theSide |
	plain := [ :value | SystemChange plain: value ifNot: [ ^ aBlock value ] ].
	theKind := SystemChange kinds, SystemChange diskKinds detect: [ :each | each == kind ] ifNone: [ ^ aBlock value ].
	theSide := #(#instance #class) detect: [ :each | each == side ] ifNone: [ side == nil ifFalse: [ ^ aBlock value ]. nil ].
	^ SystemChange basicNew
		setKind: theKind className: (plain value: className) side: theSide selector: (plain value: selector) epoch: (plain value: epoch);
		setMethod: (plain value: method) origin: (plain value: anOriginOrNil) tools: aBoolean == true;
		setSeq: (plain value: seq) package: (plain value: package) writer: (plain value: aWriterOrNil) since: (plain value: since) advances: (plain value: advances);
		setLists: (plain value: lists) time: (plain value: time);
		setSource: (plain value: source) category: (plain value: category) previousSource: (plain value: previousSource) previousCategory: (plain value: previousCategory) previousNames: (plain value: previousNames) touched: (plain value: touched);
		setMark: (SystemChange markOf: mark);
		setProperties: (plain value: properties);
		setNewMethods: (plain value: newMethods);
		complete
]

{ #category : #constants }
SystemChange class >> freshText: aStringOrNil [
	"A copy of aStringOrNil in a String of its own — a String's copy is itself, a value, and a method's source is held by the frozen code region with the method —, or nil."
	| builder |
	aStringOrNil isNil ifTrue: [ ^ nil ].
	builder := StringBuilder new.
	builder nextPutAll: aStringOrNil.
	^ builder contents
]

{ #category : #initialization }
SystemChange >> setProperties: anArrayOrNil [
	properties := anArrayOrNil
]

{ #category : #accessing }
SystemChange >> properties [
	"For #classChanged the header properties that changed, a read-only Array of Symbols, or nil (the class comment)."
	^ properties
]

{ #category : #copying }
SystemChange >> asRewritten [
	"A copy of me that says so (isRewritten)."
	^ SystemChange basicNew
		setKind: kind className: className side: side selector: selector epoch: epoch;
		setMethod: method origin: origin tools: tools;
		setSeq: seq package: package writer: writer since: since advances: advances;
		setLists: lists time: time;
		setSource: source category: category previousSource: previousSource previousCategory: previousCategory previousNames: previousNames touched: touched;
		setMark: #rewritten;
		setProperties: properties;
		setNewMethods: newMethods;
		complete
]

{ #category : #testing }
SystemChange >> isRewritten [
	"Whether the system wrote the method anew and nobody typed it: a change of its class gave a variable
	another name, which came into the method's source (§28.3, D274; mark #rewritten). Who made the change is
	my writer; the method stays the one's who wrote it last, and is protected as theirs."
	^ mark == #rewritten
]

{ #category : #initialization }
SystemChange >> setNewMethods: anArrayOrNil [
	newMethods := anArrayOrNil
]

{ #category : #accessing }
SystemChange >> newMethods [
	"The methods that came with a class's definition or new version, { side. selector } each (the class comment), a read-only Array, empty where none did."
	^ newMethods ifNil: [ (Array new: 0) asReadOnlyCopy ]
]

{ #category : #accessing }
SystemChange >> methodsAlong [
	"newMethods in one form, { className. side. selector. whether nobody typed it } each."
	^ self newMethods collect: [ :each | { each size > 2 ifTrue: [ each at: 3 ] ifFalse: [ className ]. each at: 1. each at: 2. each size > 3 } ]
]

{ #category : #accessing }
SystemChange >> asChangeOf: aCodeAspect [
	"What I am for whoever listens to aCodeAspect: where it is a method that came along with a class's change in place, the change of this method, with the source that it has now; else I myself."
	| along class method |
	(kind == #classChanged and: [ aCodeAspect kind == #method ]) ifFalse: [ ^ self ].
	along := self methodsAlong
		detect: [ :each | (each at: 1) == aCodeAspect className and: [ (each at: 2) == aCodeAspect side and: [ (each at: 3) == aCodeAspect selector ] ] ]
		ifNone: [ ^ self ].
	class := Smalltalk at: (along at: 1) ifAbsent: [ nil ].
	method := (class ~~ nil and: [ Behavior isClass: class ])
		ifTrue: [ Behavior methodOf: ((along at: 2) == #class ifTrue: [ Behavior classOf: class ] ifFalse: [ class ]) at: (along at: 3) ]
		ifFalse: [ nil ].
	^ SystemChange basicNew
		setKind: #methodChanged className: (along at: 1) side: (along at: 2) selector: (along at: 3) epoch: epoch;
		setMethod: nil origin: origin tools: tools;
		setSeq: seq package: package writer: writer since: since advances: 0;
		setLists: nil time: time;
		setSource: (method == nil ifTrue: [ nil ] ifFalse: [ SystemChange freshText: method sourceCode ])
			category: (method == nil ifTrue: [ nil ] ifFalse: [ CodeAspect categoryOf: method ])
			previousSource: nil
			previousCategory: nil
			previousNames: nil
			touched: { aCodeAspect } asReadOnlyCopy;
		setMark: ((along at: 4) ifTrue: [ #rewritten ] ifFalse: [ nil ]);
		complete
]

{ #category : #copying }
SystemChange >> withNewMethods: somePairs [
	"A copy of me that names the methods that came with the class; I myself where none did, so that two changes of the same content stay equal."
	somePairs isEmpty ifTrue: [ ^ self ].
	^ SystemChange basicNew
		setKind: kind className: className side: side selector: selector epoch: epoch;
		setMethod: method origin: origin tools: tools;
		setSeq: seq package: package writer: writer since: since advances: advances;
		setLists: lists time: time;
		setSource: source category: category previousSource: previousSource previousCategory: previousCategory previousNames: previousNames touched: touched;
		setMark: mark;
		setProperties: properties;
		setNewMethods: (somePairs collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy;
		complete
]

{ #category : #copying }
SystemChange >> withLists: someAspects [
	"A copy of me naming someAspects, the query lists of the methods I added, replaced or removed."
	^ SystemChange basicNew
		setKind: kind className: className side: side selector: selector epoch: epoch;
		setMethod: method origin: origin tools: tools;
		setSeq: seq package: package writer: writer since: since advances: advances;
		setLists: someAspects time: time;
		setSource: source category: category previousSource: previousSource previousCategory: previousCategory previousNames: previousNames touched: touched;
		setMark: mark;
		setProperties: properties;
		setNewMethods: newMethods;
		complete
]

{ #category : #copying }
SystemChange >> withProperties: someSymbols lists: someAspects [
	"A copy of me, a class's change, naming someSymbols, the header properties that changed, and someAspects."
	^ SystemChange basicNew
		setKind: kind className: className side: side selector: selector epoch: epoch;
		setMethod: method origin: origin tools: tools;
		setSeq: seq package: package writer: writer since: since advances: advances;
		setLists: someAspects time: time;
		setSource: source category: category previousSource: previousSource previousCategory: previousCategory previousNames: previousNames touched: touched;
		setMark: mark;
		setProperties: someSymbols;
		setNewMethods: newMethods;
		complete
]

{ #category : #accessing }
SystemChange >> lists [
	"The query lists (CodeAspects) of the methods a class's definition, declaration, new version or removal added, replaced or removed, a read-only Array (the class comment)."
	^ lists ifNil: [ (Array new: 0) asReadOnlyCopy ]
]

{ #category : #accessing }
SystemChange >> previousCategory [
	"The replaced or removed method's category as a Symbol, or nil (previousCategoryName's alias)."
	^ previousCategory
]

{ #category : #accessing }
SystemChange >> previousNames [
	"{ selectors. class names } the replaced or removed method's literal frame held, or nil (the class comment)."
	^ previousNames
]

{ #category : #accessing }
SystemChange >> time [
	"When the change was made, the wall clock's milliseconds since 1970, or nil (the class comment)."
	^ time
]

{ #category : #accessing }
SystemChange >> kind [
	"One of SystemChange kinds: #methodAdded, #methodChanged, #methodRemoved, #classDeclared or
	#globalBound, or one of M7's #classDefined, #classChanged, #classVersioned, #classRemoved,
	#packageDefined, #packageChanged (since slice WS-K42) and #packageRemoved (ADR-021 C.7)."
	^ kind
]

{ #category : #accessing }
SystemChange >> className [
	"The Symbol naming the changed class (its instance side), or the global's name."
	^ className
]

{ #category : #accessing }
SystemChange >> side [
	"#instance or #class for a method change, nil otherwise."
	^ side
]

{ #category : #accessing }
SystemChange >> selector [
	"The changed method's selector, or nil."
	^ selector
]

{ #category : #accessing }
SystemChange >> epoch [
	"The code-modification epoch read just after the change (§28.3)."
	^ epoch
]

{ #category : #accessing }
SystemChange >> method [
	"The CompiledMethod an installation (#methodAdded, #methodChanged) installed, or nil (slice WS-MC1a; ADR-035 J.9)."
	^ method
]

{ #category : #accessing }
SystemChange >> origin [
	"The handle of the MCP workspace the change was made for (ChangeJournal origin when it was built), or nil (slice WS-MC1a; ADR-035 C.4)."
	^ origin
]

{ #category : #accessing }
SystemChange >> seq [
	"The notifier's number of the change, in acceptance order, or nil before it was published (slice WS-MV1; ADR-035 K.3)."
	^ seq
]

{ #category : #accessing }
SystemChange >> package [
	"The Symbol naming the package the change concerns, or nil (the class comment; slice WS-MV1)."
	^ package
]

{ #category : #accessing }
SystemChange >> writer [
	"Who made the change, in the change journal's words, or nil (the class comment; slice WS-MV1)."
	^ writer
]

{ #category : #accessing }
SystemChange >> sessionWord [
	"The session part of the writer — 'workspace w…', 'browser session 3', 'mcp' —, an evaluation's included ('evaluation in browser session 3' is browser session 3's), or nil: what a dependent's owner names (CodeDependent >> owner; slice WS-MV1)."
	^ self class sessionWordOf: writer
]

{ #category : #testing }
SystemChange >> isMadeBy: anOwnerWord [
	"Whether the session anOwnerWord names (a dependent's owner: 'workspace w…', 'browser session 3') made the change, its own tool request or one of its evaluations (slice WS-MV1; ADR-035 K.2: a workspace's own change notifies it not)."
	anOwnerWord isNil ifTrue: [ ^ false ].
	^ self sessionWord = anOwnerWord
]

{ #category : #accessing }
SystemChange >> hasPrevious [
	"Whether the change replaced or removed a method (#methodChanged, a #methodRemoved of one)."
	^ previousNames notNil
]

{ #category : #accessing }
SystemChange >> since [
	"The code-modification epoch read before the change's first primitive, or nil (slice WS-MV1)."
	^ since
]

{ #category : #accessing }
SystemChange >> advances [
	"How many times the change advanced the code-modification epoch (the class comment; slice WS-MV1)."
	^ advances ifNil: [ self class advancesOf: kind ]
]

{ #category : #testing }
SystemChange >> isClassChange [
	"Whether the change concerns a whole class (#classDeclared, #classDefined, #classChanged, #classVersioned, #classRemoved)."
	^ #(#classDeclared #classDefined #classChanged #classVersioned #classRemoved) includes: kind
]

{ #category : #testing }
SystemChange >> isPackageChange [
	"Whether the change is a package's (#packageDefined, #packageChanged, #packageRemoved)."
	^ #(#packageDefined #packageChanged #packageRemoved) includes: kind
]

{ #category : #testing }
SystemChange >> isThroughTools [
	"Whether PackageManager's turn made the change for a tool's request — whose changes the sources writer follows — rather than the direct path or another apply, whose changes no file receives (slice WS-MC1a; ADR-035 F.3)."
	^ tools == true
]

{ #category : #testing }
SystemChange >> isMethodChange [
	"Whether the change installed or removed a method: one naming a selector — not a file on disk (isOnDisk; slice WS-MV5), which changed nothing in the image."
	^ selector notNil and: [ self isOnDisk not ]
]

{ #category : #initialization }
SystemChange >> setMark: aMarkOrNil [
	mark := aMarkOrNil
]

{ #category : #testing }
SystemChange >> isReturned [
	"Whether I tell of a file back at its base (slice WS-K45b; mark #returned): a change on disk announced before is gone, the file holding what the image last read or wrote there again; a record of a file on disk otherwise, and of a change the image made, is not."
	^ mark == #returned or: [ mark == #returnedOfMany ]
]

{ #category : #testing }
SystemChange >> isUnread [
	"Whether I tell of a file on disk the poll could not read — no Tonel, too large, no UTF-8 (slice WS-K45b; mark #unread) —, whose change nothing takes in: the file is fixed, or the image restarted from the files."
	^ mark == #unread or: [ mark == #unreadOfMany ]
]

{ #category : #testing }
SystemChange >> isOneOfMany [
	"Whether I tell of one of many files that changed on disk at once, as after a branch was switched in git (SourcesWriter class >> manyFiles). Claude's workspaces are told of them in one notice."
	^ mark == #many or: [ mark == #returnedOfMany or: [ mark == #unreadOfMany ] ]
]

{ #category : #testing }
SystemChange >> isOnDisk [
	"Whether I tell of a file on disk that differs from the image (diskKinds; ADR-035 K.8, slice WS-MV5) rather than of a change the image made."
	^ self class diskKinds includes: kind
]

{ #category : #printing }
SystemChange >> printOn: aStream [
	aStream nextPutAll: 'SystemChange('; print: kind; space; nextPutAll: className asString.
	side == #class ifTrue: [ aStream nextPutAll: ' class' ].
	selector isNil ifFalse: [ aStream nextPutAll: ' >> '; print: selector ].
	aStream nextPutAll: ' epoch '; print: epoch.
	seq isNil ifFalse: [ aStream nextPutAll: ' seq '; print: seq ].
	aStream nextPut: $)
]
