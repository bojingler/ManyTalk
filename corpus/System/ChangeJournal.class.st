"I am the change journal's one seam (ADR-035 J.3, J.9; slice WS-MC1a): every party that changes code or evaluates on a tool's behalf records it through ChangeJournal record:, and nothing else reaches the journal. With no recorder installed, record: answers its entry and records nothing; since slice WS-RJ1 the MCP endpoint installs, under a project, the journal's recorder — McpJournal (Mcp-Server), an actor appending each entry as a JSON line through the host's confined fileAppend — and records its own entries through me too: a unit's close, a recovery, the stop.

The parties, each through record: (ChangeJournalEntry builds the entries):
- PackageManager's turn, after each apply that changed something (PackageManager >> apply:origin:filesFollow:): the request, its target's prior state, the epoch after it, the workspace handle and whether a files entry follows — the journal's order is the manager's apply order;
- the session that asked the sources writer, once the writer answered (ToolSession >> journalFilesOf:change:): the files it wrote for that change, an empty list included, keyed by the change's sequence number, which the manager's turn assigns (CodeChangeResult >> sequence). The files cannot be in the manager's entry: the writer is asked after the manager's turn, and the writer's turns ask PackageManager (packageNames, packageNamed:), so a manager turn waiting on the writer would deadlock — the integrator's ruling within D122, option (a): one seam, two entries, the reply waiting for both, and a change that writes no file saying so in its first entry (files #()), so that a code change whose entry says files #follow without a files entry is always the crash case;
- the session, for every evaluation (ToolSession >> evaluate:id:) and every test run (ToolSession >> journalTestRun:counts:outcome:): its source or selection and its outcome;
- the MCP endpoint, for every change record SystemChangeNotifier announces that the tools did not make — the methods evaluations installed (F.3), a global bound, an evaluation's own PackageManager apply: — taking the method from the record (SystemChange >> method), never from a lookup; and a #gap entry for change records its feed missed (a counting subscription's gap mark, SystemChangeNotifier subscribeCountingGaps:), so that no record is lost silently.

What the seam does not itemize: since slice WS-MV1 (ADR-035 K.2, J.9's boundary moved) the code-modification primitives' own selectors — SystemDictionary >> primAt:put: and primRemoveKey:, Behavior >> primAddSelector:withMethod: and primRemoveSelector:, Behavior class >> primDefine:, Class >> primBind and primUpdate:, ValueClass class >> primNamed:fields:equalityKey:constraints:... — announce their change as the public selectors do, so that what an evaluation changes through them becomes an #installed entry (the endpoint records it, the record naming its writer); what is not itemized is a change through the private primitive methods (privateAddSelector:withMethod:, privateDefine:, …), which announce nothing: the notifier counts its epoch as a gap, which the endpoint records as a #gap entry, and the journal's reader still compares the code-modification epoch's advances with the entries it saw (an evaluation's since and epoch), the backstop of WS-RJ1.

The writer (slice WS-MV1): a third dynamic binding, writer:during: and writer, says who the current process changes code for in the journal's words — 'workspace w…', 'browser session 3', 'evaluation in workspace w…', 'evaluation in browser session 3', 'recovery' —, which PackageManager's turn binds to the request's writer (origin:writer:throughTools:during:) and a session's evaluation and test run to their own, so that every change record names its maker (SystemChange >> writer, ADR-035 K.3's origin).

Every entry carries the workspace handle it was made for: the origin, a dynamic binding (origin:during:, origin) that a workspace's evaluation and the manager's turn for a workspace's request establish, so that the change records SystemChange builds meanwhile carry it too. settle answers once the recorder has handled every entry recorded before it; a tool reply waits for it, so that every entry a call made is recorded before the call is answered (J.3: appended before the reply).

The recorder (install:, a var class variable whose writers are my class-side initialize, install: and uninstall): nil — the default — records nothing; an ActorReference records each entry as a request #record: (and #settle) that its turn answers once the entry is appended, WS-RJ1's ChangeJournal actor; the SharedReference of a SharedQueue of many producers puts each entry on the queue, the tests' recorder. A recorder that fails never fails the change: record: reports nothing and goes on, as J.3's capped journal lets a session go on without one. A recorder actor must never ask PackageManager, whose turn waits on it.

The texts recovery compares (slice WS-RJ1): textOfState: writes a change's prior state one way only, the text a journal's code change keeps and a replay expects (PackageManager's expecting:), and state:matches: compares two, a method's source by its words; writerFor:throughTools: names a change's writer where its maker named none.

Reading (J.4; the host reads the journal, crates/manytalk/src/journal/read.rs; these are the in-image stub's rules): attributionIn: tells, over a sequence of entries, which written files are the image's own work — a code change's files entry found — and which code changes left their files unattributed — an entry saying files #follow whose files entry is missing, the crash between the two —, whose files J.4 keeps and lists rather than restores."
Class {
	#name : #ChangeJournal,
	#superclass : #IdentityObject,
	#classVars : [ 'var Recorder', 'Origin', 'Tools', 'Writer', 'Announcement' ],
	#category : 'System'
}

{ #category : #'class initialization' }
ChangeJournal class >> initialize [
	"Boot phase (ADR-014 §1): no recorder — the seam records nothing until one is installed — and the origin's DynamicBinding, unbound (nil) outside a workspace's extent. Since the re-review of slice WS-MV3 the three bindings are ChangeJournalBindings, which a workspace's evaluation cannot rebind."
	Recorder := nil.
	Origin := ChangeJournalBinding default: nil.
	Tools := ChangeJournalBinding default: false.
	Writer := ChangeJournalBinding default: nil.
	Announcement := ChangeJournalBinding default: false
]

{ #category : #recording }
ChangeJournal class >> record: aChangeJournalEntry [
	"The one seam: hand aChangeJournalEntry to the recorder — nothing without one (the no-op recorder until WS-RJ1), a request #record: to a recorder actor, waited for, or a put on a recorder queue — and answer it. A recorder that fails is passed over: the change it records stands."
	| recorder |
	"Since slice WS-MV6 (the audit's group 9) an entry of my own class and plain data alone
	(ChangeJournalEntry class >> isPlainEntry:), told by class: the recorder's turns write the
	journal's file and the endpoint's replay reads it."
	(ChangeJournalEntry isPlainEntry: aChangeJournalEntry) ifFalse: [ ^ InvalidArgument signal: 'ChangeJournal record: takes a ChangeJournalEntry of plain data' ].
	recorder := Recorder.
	recorder isNil ifTrue: [ ^ aChangeJournalEntry ].
	[ (Behavior classOf: recorder) == ActorReference
		ifTrue: [ (recorder request: #record: with: aChangeJournalEntry) value ]
		ifFalse: [ (SharedQueue on: recorder) nextPut: aChangeJournalEntry ] ]
		on: Error
		do: [ :error | error return: nil ].
	^ aChangeJournalEntry
]

{ #category : #recording }
ChangeJournal class >> settle [
	"Answer once the recorder has handled every entry recorded before: a request #settle to a recorder actor, waited for; at once for a recorder queue, whose puts are complete when they return, and without a recorder. A tool reply waits for it (ADR-035 J.3, J.9)."
	| recorder |
	recorder := Recorder.
	(Behavior classOf: recorder) == ActorReference ifFalse: [ ^ self ].
	[ (recorder request: #settle) value ] on: Error do: [ :error | error return: nil ]
]

{ #category : #recording }
ChangeJournal class >> isRecording [
	"Whether a recorder is installed: the seam's callers read what only a recorder needs — a change's prior state — only then."
	^ Recorder notNil
]

{ #category : #recording }
ChangeJournal class >> recorder [
	"The installed recorder — an ActorReference, the SharedReference of a SharedQueue — or nil."
	^ Recorder
]

{ #category : #recording }
ChangeJournal class >> install: aRecorderOrNil [
	"Install aRecorderOrNil — an ActorReference whose behaviour answers record: and settle, the SharedReference of a SharedQueue of many producers, or nil for none — and answer the recorder it replaces. InvalidArgument for anything else."
	| previous |
	self isWorkspaceEvaluation ifTrue: [ ^ CodeChangeConflict signal: 'an evaluation or a test run in an MCP workspace doesn''t change who records the changes of code' ].
	"Since slice WS-MV6 told by class without a message to it: record: asks the recorder's class
	in every process that records — PackageManager's turn, the endpoint's —, where an object of a
	program's own class would have run its isKindOf:."
	(aRecorderOrNil == nil or: [ (Behavior classOf: aRecorderOrNil) == ActorReference or: [ (Behavior classOf: aRecorderOrNil) == SharedReference ] ])
		ifFalse: [ ^ InvalidArgument signal: 'a journal recorder is an ActorReference, the SharedReference of a SharedQueue, or nil' ].
	previous := Recorder.
	Recorder := aRecorderOrNil.
	^ previous
]

{ #category : #recording }
ChangeJournal class >> uninstall [
	"Remove the recorder; answer it."
	^ self install: nil
]

{ #category : #origin }
ChangeJournal class >> origin [
	"The handle of the MCP workspace the current process works for — the innermost origin:during: of this process, inherited by the children it creates, and since slice WS-MV3b by the turns of an actor an evaluation spawned (environmentOf:origin:) —, or nil (also before the boot phase made the binding)."
	Origin isNil ifTrue: [ ^ nil ].
	^ Origin value
]

{ #category : #origin }
ChangeJournal class >> origin: aHandleOrNil during: aBlock [
	"Evaluate aBlock with origin answering aHandleOrNil (a String or nil) in this process and the children it creates meanwhile, and answer its value; the previous origin comes back on every exit."
	Origin isNil ifTrue: [ ^ aBlock value ].
	^ Origin value: aHandleOrNil during: aBlock
]

{ #category : #origin }
ChangeJournal class >> origin: aHandleOrNil throughTools: aBoolean during: aBlock [
	"As origin:during:, and with isThroughTools answering aBoolean meanwhile: PackageManager's turn binds it true for a tool's request (apply:origin:filesFollow:ifRefused:), whose changes the sources writer follows, false for any other apply — an evaluation's own PackageManager apply: among them, whose changes no file receives (F.3)."
	Tools isNil ifTrue: [ ^ self origin: aHandleOrNil during: aBlock ].
	^ Tools value: aBoolean == true during: [ self origin: aHandleOrNil during: aBlock ]
]

{ #category : #origin }
ChangeJournal class >> origin: aHandleOrNil writer: aWriterOrNil throughTools: aBoolean during: aBlock [
	"As origin:throughTools:during:, and with writer answering aWriterOrNil meanwhile (slice WS-MV1): PackageManager's turn binds the request's writer, so that the change records it publishes say who asked (SystemChange >> writer)."
	"The writer bound innermost, so that the turn binding an evaluation's own apply: (its writer 'evaluation in workspace w…') binds the origin and the tools' flag first, which a workspace's evaluation could not rebind (ChangeJournalBinding)."
	^ self origin: aHandleOrNil throughTools: aBoolean during: [ self writer: aWriterOrNil during: aBlock ]
]

{ #category : #origin }
ChangeJournal class >> writer [
	"Who the current process changes code for, in the journal's words — 'workspace w…', 'browser session 3', 'mcp', 'evaluation in …', 'recovery' — or nil: the innermost writer:during: of this process, inherited by the children it creates (slice WS-MV1; ADR-035 K.3: each change of the stream carries its origin) and, since slice WS-MV3b, by every turn of an actor an evaluation spawned, its initialization environment (environmentOf:origin:). What SystemChange records as its writer."
	Writer isNil ifTrue: [ ^ nil ].
	^ Writer value
]

{ #category : #origin }
ChangeJournal class >> writer: aWriterOrNil during: aBlock [
	"Evaluate aBlock with writer answering aWriterOrNil (a String or nil) in this process and the children it creates meanwhile, and answer its value; the previous writer comes back on every exit (slice WS-MV1)."
	Writer isNil ifTrue: [ ^ aBlock value ].
	^ Writer value: aWriterOrNil during: aBlock
]

{ #category : #origin }
ChangeJournal class >> isWorkspaceEvaluation [
	"Whether the current process runs an MCP workspace's evaluation or test run: its writer 'evaluation in workspace w…' (ToolSession >> asEvaluationDo:), which it cannot rebind (ChangeJournalBinding) — what the install point's check of another writer's method asks (SystemChangeNotifier class >> conflictOfEvaluationIn:selector:; the review of slice WS-MV3, M1)."
	| writer |
	writer := self writer.
	^ (writer isKindOf: String) and: [ writer beginsWith: 'evaluation in workspace ' ]
]

{ #category : #origin }
ChangeJournal class >> writerOfSender [
	"In an actor's turn, who the process that sent the turn's message changes code for (writer), as the runtime noted it, or nil (ChangeJournalBinding >> valueOfSender). What a service signs a change with, and whom it lets do what, hangs on this and never on an argument."
	^ Writer isNil ifTrue: [ nil ] ifFalse: [ Writer valueOfSender ]
]

{ #category : #origin }
ChangeJournal class >> originOfSender [
	"The same of the workspace that the sender works for (origin)."
	^ Origin isNil ifTrue: [ nil ] ifFalse: [ Origin valueOfSender ]
]

{ #category : #origin }
ChangeJournal class >> isSentByWorkspaceEvaluation [
	"Whether the running turn's message comes from an evaluation or a test run of an MCP workspace, from a process or from an actor that one started (isWorkspaceEvaluation, asked of the sender)."
	| writer |
	writer := self writerOfSender.
	^ (writer isKindOf: String) and: [ writer beginsWith: 'evaluation in workspace ' ]
]

{ #category : #origin }
ChangeJournal class >> isEvaluation [
	"Whether the current process runs an evaluation or a test run — a browser tab's or an MCP workspace's: its writer 'evaluation…' —, whose actors carry its writer and workspace into their turns (slice WS-MV3b; Actor class >> spawn:with:, ChangeJournalCarrier)."
	| writer |
	writer := self writer.
	^ (writer isKindOf: String) and: [ writer beginsWith: 'evaluation' ]
]

{ #category : #origin }
ChangeJournal class >> announcement [
	"The binding that is true while SystemChangeNotifier notify: hands a record over, and never otherwise, nil before the boot phase made it: what tells the service, in its own turn, a record of a change that was made from one that an evaluation sends it (ChangeJournalBinding >> trueDuring:, valueOfSender)."
	^ Announcement
]

{ #category : #origin }
ChangeJournal class >> environmentOf: aWriter origin: anOriginOrNil [
	"The initialization environment of an actor an evaluation spawned (slice WS-MV3b; spec §13.3; ChangeJournalCarrier): my writer and origin bindings with the evaluation's values, which every later turn of the actor starts with bound — and every child such a turn creates inherits —, so that the actor changes code for the evaluation. A nil value is left out, unbound reading as nil: the runtime takes only the bindings the spawner had, with its values (Actor class >> declareEnvironment:; the second review of slice WS-MV3b)."
	^ ({ { Writer. aWriter }. { Origin. anOriginOrNil } } reject: [ :each | (each at: 2) isNil ]) asArray
]

{ #category : #origin }
ChangeJournal class >> isThroughTools [
	"Whether the current process applies a tool's change in PackageManager's turn (origin:throughTools:during:): what makes a change record one the tools made (SystemChange >> isThroughTools)."
	Tools isNil ifTrue: [ ^ false ].
	^ Tools value == true
]

{ #category : #recording }
ChangeJournal class >> writerFor: anOriginOrNil throughTools: aBoolean [
	"The writer a journal entry names when its maker named none (slice WS-RJ1; ADR-035 J.3): for a tool's request the workspace it came for, else 'tools'; for a change no tool asked for — an evaluation's own PackageManager apply:, a method an evaluation installed — 'evaluation', with the workspace it ran in."
	aBoolean == true ifTrue: [ ^ anOriginOrNil isNil ifTrue: [ 'tools' ] ifFalse: [ 'workspace ', anOriginOrNil ] ].
	^ anOriginOrNil isNil ifTrue: [ 'evaluation' ] ifFalse: [ 'evaluation in workspace ', anOriginOrNil ]
]

{ #category : #reading }
ChangeJournal class >> textOfState: aPriorState [
	"A code change's prior state (PackageManager >> priorStateOf:: #absent, #noSource, a method's source, a class's or a package's parts — Symbols, Strings, Integers and Arrays of them —, or nil when it was not read) as the text the journal keeps (slice WS-RJ1; ADR-035 J.3) and a replay compares (J.4 item 4): 'absent', 'unknown', 'noSource', 'source:' and the method's source, or 'state:' and the parts written one way only — a Symbol #name, a String quoted with its quotes doubled, an Integer, nil, an Array in parentheses, separated by spaces —, so that two states have one text exactly when they are equal."
	aPriorState isNil ifTrue: [ ^ 'unknown' ].
	aPriorState == #absent ifTrue: [ ^ 'absent' ].
	aPriorState == #noSource ifTrue: [ ^ 'noSource' ].
	((aPriorState isKindOf: String) and: [ (aPriorState isKindOf: Symbol) not ]) ifTrue: [ ^ 'source:', aPriorState ].
	^ 'state:', (self partsText: aPriorState)
]

{ #category : #reading }
ChangeJournal class >> state: aStateText matches: anotherStateText [
	"Whether two prior states' texts (textOfState:) name one state (slice WS-RJ1; J.4 item 4): equal texts, or two methods' sources with the same words — whitespace apart, since a method saved through the tools and the same method read back from its Tonel file after a rebuild differ in the whitespace between its pattern and its body (the file's form). Whitespace inside a string literal is compared as whitespace too: such a difference alone is taken for none."
	aStateText = anotherStateText ifTrue: [ ^ true ].
	((aStateText beginsWith: 'source:') and: [ anotherStateText beginsWith: 'source:' ]) ifFalse: [ ^ false ].
	^ aStateText substrings = anotherStateText substrings
]

{ #category : #reading }
ChangeJournal class >> partsText: anObject [
	"The parts of a prior state written one way only (textOfState:)."
	| out |
	anObject isNil ifTrue: [ ^ 'nil' ].
	(anObject isKindOf: Symbol) ifTrue: [ ^ '#', anObject asString ].
	(anObject isKindOf: String) ifTrue: [ | quoted |
		quoted := StringBuilder new.
		quoted nextPut: $'.
		anObject do: [ :each |
			each = $' ifTrue: [ quoted nextPut: $' ].
			quoted nextPut: each ].
		quoted nextPut: $'.
		^ quoted contents ].
	anObject isInteger ifTrue: [ ^ anObject printString ].
	anObject isArray ifFalse: [ ^ anObject printString ].
	out := StringBuilder new.
	out nextPutAll: '('.
	anObject doWithIndex: [ :each :index |
		index > 1 ifTrue: [ out nextPutAll: ' ' ].
		out nextPutAll: (self partsText: each) ].
	out nextPutAll: ')'.
	^ out contents
]

{ #category : #reading }
ChangeJournal class >> attributionIn: someEntries [
	"J.4's attribution over someEntries in journal order — the stub of WS-RJ1's reader, pairing a code change and its files entry by the change's sequence number, which the manager's turn assigns, one per change (a package change advances no code-modification epoch, so the epoch is no key): a Dictionary with 'attributed', the paths of the files entries that follow their code change (the image's own work, which recovery restores), 'unattributed', the sequence numbers of the code changes whose entry says files #follow and whose files entry is missing (the crash between the two: the files they wrote are not known, so recovery keeps and lists whatever differs rather than restoring it), and 'unmatched', the sequence numbers of files entries no code change announced."
	| pending attributed unmatched |
	pending := OrderedCollection new.
	attributed := OrderedCollection new.
	unmatched := OrderedCollection new.
	someEntries do: [ :entry |
		(entry kind == #codeChange and: [ entry filesFollow ]) ifTrue: [ pending add: entry sequence ].
		entry kind == #filesWritten ifTrue: [
			(pending includes: entry sequence)
				ifTrue: [
					pending remove: entry sequence.
					attributed addAll: entry files ]
				ifFalse: [ unmatched add: entry sequence ] ] ].
	^ Dictionary new
		at: 'attributed' put: attributed asArray;
		at: 'unattributed' put: pending asArray;
		at: 'unmatched' put: unmatched asArray;
		yourself
]
