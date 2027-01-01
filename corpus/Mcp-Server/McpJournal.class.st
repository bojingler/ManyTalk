"The change journal's recorder (ADR-035 J.3, J.5, J.8; the administrator's decision D122; slice WS-RJ1): the actor the MCP endpoint spawns at its start under manytalk mcp --project (spawnPath:seq:unit:size:cap:, named change journal) and installs as ChangeJournal's recorder, so that every entry the seam's parties record — PackageManager's turn, the sessions, the endpoint — reaches me as a request record:, answered once the entry's line is appended: handed to the operating system before the call that made it is answered (J.3's durability). My turns never ask PackageManager, whose turn waits on me (ChangeJournal's class comment).

A line is one JSON object (lineOf:), appended through SystemJournal append:line:sync: (the host's fileAppend, confined to the project's build/journal/journal.jsonl): session — the session's id, 16 hexadecimal digits the host chose at its start and keeps through its recoveries, so that whose change is whose stays readable should several sessions share a project (ADR-035 K.6, proposed) —, seq — mine, one per entry, going on from the start's record, a files entry repeating its code change's (the manager's sequence number, which keys the pair, is mine to translate: sequences) —, time (wall-clock milliseconds), unit — the open unit, the next one after a #unitClosed —, kind, workspace (an MCP workspace's handle, or null), writer (who made it: 'workspace w…', 'browser session 3', 'mcp', 'evaluation …', 'recovery'; ChangeJournal writerFor:throughTools: where the maker named none — D139: several writers share one image), since slice WS-MV7 client where the writer is an MCP workspace that a Claude Code session opened (open_workspace's client, which the endpoint tells me, client:ofWorkspace: — the administrator's decision D144: the session is the writer, and a later start restores its changes as the session's; since slice WS-MV8, D146, the one writer name of all of one's sessions instead where the endpoint was given one), epoch, and the kind's fields: a code change's request (changeOf:) with its prior state as ChangeJournal textOfState: writes it, the manager's sequence number and files follow or []; a files entry's paths each with the SHA-256 the host wrote (SystemJournal writtenHashOf:); an evaluation's source, handles, outcome, print string and since; a test run's selection, counts and outcome; an installed method's record with its source and category; a gap's count; the endpoint's #unitClosed (manifest, files, intents, label), #recovered (to, reason, report) and #stop. The host's reader validates every one of these (crates/manytalk/src/journal/read.rs). A #unitClosed and a #stop are synced to the device (J.3: a machine's crash loses at most the open unit's tail).

The cap (J.3): the host refuses an append past 256 MiB; I close the journal before, once a line would leave less than reserve bytes below the cap, with a last line journalClosed saying why, and drop every later entry — status says so, and the endpoint's replies and image_info say that recovery is down to snapshots. A line longer than lineLimit is recorded as a gap of one, and so is an append the host refuses (the journal is then closed: a write that failed once is not tried again). status answers { next seq. open unit. whether an entry came since the last unit closed. closed. size. why closed or nil }.

For the tests I am made over another host than SystemJournal (on:host:seq:unit:size:cap:) and used as a plain object."
Class {
	#name : #McpJournal,
	#superclass : #IdentityObject,
	#instVars : [ 'path', 'host', 'session', 'seq', 'unit', 'size', 'cap', 'closed', 'dirty', 'sequences', 'limit', 'clients' ],
	#category : 'Mcp-Server'
}

{ #category : #constants }
McpJournal class >> actorName [
	"The actor's name, which the processes tool shows."
	^ 'change journal'
]

{ #category : #constants }
McpJournal class >> reserve [
	"How many bytes below the cap the journal closes, room for its last line."
	^ 65536
]

{ #category : #constants }
McpJournal class >> clientLimit [
	"The most workspaces whose Claude Code session I remember for the lines (D144)."
	^ 4096
]

{ #category : #constants }
McpJournal class >> lineLimit [
	"The longest line written (the host's reader takes no field longer than 4 MiB)."
	^ 4 * 1024 * 1024
]

{ #category : #'instance creation' }
McpJournal class >> on: aPath host: aHost session: aSessionId seq: aSeq unit: aUnit size: aSize cap: aCap [
	"A recorder appending to the journal at aPath through aHost — SystemJournal, or the tests' — for the session aSessionId (16 hexadecimal digits, the host's), from sequence number aSeq and unit aUnit on, the journal aSize bytes long and capped at aCap."
	^ self basicNew setPath: aPath host: aHost session: aSessionId seq: aSeq unit: aUnit size: aSize cap: aCap
]

{ #category : #'instance creation' }
McpJournal class >> newActorBehaviour: anArray [
	"The init turn (ADR-017 E.1): { path. session. seq. unit. size. cap }, over SystemJournal."
	^ self on: (anArray at: 1) host: SystemJournal session: (anArray at: 2) seq: (anArray at: 3) unit: (anArray at: 4) size: (anArray at: 5) cap: (anArray at: 6)
]

{ #category : #'instance creation' }
McpJournal class >> spawnPath: aPath session: aSessionId seq: aSeq unit: aUnit size: aSize cap: aCap [
	"Spawn the recorder actor over the journal the start's record named and answer its reference."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec name: self actorName; arguments: { aPath. aSessionId. aSeq. aUnit. aSize. aCap } asReadOnlyCopy ])) reference
]

{ #category : #initialization }
McpJournal >> setPath: aPath host: aHost session: aSessionId seq: aSeq unit: aUnit size: aSize cap: aCap [
	path := aPath.
	host := aHost.
	session := aSessionId.
	seq := aSeq.
	unit := aUnit.
	size := aSize.
	cap := aCap.
	closed := nil.
	dirty := false.
	sequences := Dictionary new.
	clients := Dictionary new.
	limit := self class lineLimit
]

{ #category : #initialization }
McpJournal >> lineLimit: anInteger [
	"The longest line written, lineLimit by default; the tests set a shorter one."
	limit := anInteger
]

{ #category : #constants }
McpJournal class >> serviceProtocol [
	"The selectors my turns take as the journal's recorder (acceptsActorMessage:; ADR-017's amendment on an actor's protocol, slice WS-MV6): the seam's and the endpoint's. Every other — instVarAt:put:, perform:with:, append:entry: — is refused before it runs, whoever holds my reference (ChangeJournal recorder)."
	^ #(#record: #client:ofWorkspace: #settle #status)
]

{ #category : #constants }
McpJournal class >> evaluationKinds [
	"The entries that a process of an evaluation in a workspace may send: about itself, none that says who wrote what."
	^ #(#evaluation #testRun #choice)
]

{ #category : #'actor behaviour' }
McpJournal >> acceptsActorMessage: aSelector [
	"A turn of my protocol alone (serviceProtocol; slice WS-MV6); whose workspace is whose is not for an evaluation to say."
	(aSelector == #client:ofWorkspace: and: [ ChangeJournal isSentByWorkspaceEvaluation ]) ifTrue: [ ^ false ].
	^ self class serviceProtocol includes: aSelector
]

{ #category : #requests }
McpJournal >> record: aChangeJournalEntry [
	"The seam's request (ChangeJournal record:): the entry's line appended — synced for a #unitClosed or a #stop — before I answer. Answers whether it was. Since slice WS-MV6 an entry of plain data alone, told by class (ChangeJournalEntry class >> isPlainEntry:), as the seam checked it in the recording process: one sent to me another way is not written."
	| line |
	closed isNil ifFalse: [ ^ false ].
	(ChangeJournalEntry isPlainEntry: aChangeJournalEntry) ifFalse: [ ^ false ].
	"What changed the code is for its makers to say, PackageManager's turn and the endpoint: an evaluation that wrote such a line would name itself, or anybody, as the writer that the next start goes by."
	(ChangeJournal isSentByWorkspaceEvaluation and: [ (self class evaluationKinds includes: aChangeJournalEntry kind) not ]) ifTrue: [ ^ false ].
	line := self lineOf: aChangeJournalEntry.
	line isNil ifTrue: [ ^ false ].
	^ self append: line entry: aChangeJournalEntry
]

{ #category : #requests }
McpJournal >> client: aClient ofWorkspace: aHandle [
	"The endpoint's one-way message when a workspace opens (slice WS-MV7; the administrator's decision D144): the Claude Code session that opened it, which every later line its writer names carries (client), so that a later start restores its changes as that session's — the first naming stands, at most clientLimit kept."
	((SystemChange isPlainText: aClient) and: [ (SystemChange isPlainText: aHandle) and: [ (self handleOf: aHandle) notNil ] ]) ifFalse: [ ^ self ].
	(clients includesKey: aHandle) ifTrue: [ ^ self ].
	clients size >= self class clientLimit ifTrue: [ ^ self ].
	clients at: aHandle asString copy put: aClient asString copy
]

{ #category : #requests }
McpJournal >> settle [
	"Every entry recorded before is appended: record: answers only then."
	^ true
]

{ #category : #requests }
McpJournal >> status [
	"{ next seq. open unit. whether an entry came since the last unit closed. closed. size. why closed or nil }, read-only."
	^ { seq. unit. dirty. closed notNil. size. closed } asReadOnlyCopy
]

{ #category : #appending }
McpJournal >> append: aLine entry: anEntry [
	"Append aLine, a JSON object's text, as one line; at the cap the journal closes instead (the class comment)."
	| bytes kind |
	kind := anEntry kind.
	bytes := aLine utf8Encoded size + 1.
	bytes > limit ifTrue: [ | gap |
		"The review's m4: a gap of one in the entry's place, with its seq — a code change's still announcing its files entry —, which the reader steps over; a files entry never grows so large."
		kind == #filesWritten ifTrue: [ ^ false ].
		gap := ChangeJournalEntry gap: 1 epoch: anEntry epoch.
		^ self append: (self gapLineFor: anEntry bytes: bytes) entry: gap ].
	size + bytes > (cap - self class reserve) ifTrue: [
		self close: 'the journal reached ', size printString, ' of its ', cap printString, ' bytes: recovery is down to the snapshots'.
		^ false ].
	size := [ host append: path line: aLine, (String with: Character lf) sync: (kind == #unitClosed or: [ kind == #stop ]) ]
		on: Error
		do: [ :error |
			closed := 'an append failed: ', error messageText asString.
			^ false ].
	"A files entry repeats its code change's seq."
	kind == #filesWritten ifFalse: [ seq := seq + 1 ].
	kind == #unitClosed
		ifTrue: [
			unit := unit + 1.
			dirty := false ]
		ifFalse: [ (#(#recovered #stop) includes: kind) ifFalse: [ dirty := true ] ].
	^ true
]

{ #category : #appending }
McpJournal >> gapLineFor: anEntry bytes: anInteger [
	"The gap line in the place of anEntry, too large for a line (the review's m4): its seq, a count of one and why; for a code change announcing its files, the manager's sequence number and files follow, so that its files entry pairs with the gap and the image's writes stay attributed."
	| line |
	line := Dictionary new
		at: 'seq' put: seq;
		at: 'session' put: session;
		at: 'time' put: SystemClock wallMillis;
		at: 'unit' put: unit;
		at: 'kind' put: 'gap';
		at: 'workspace' put: (self handleOf: anEntry workspace);
		at: 'epoch' put: anEntry epoch;
		at: 'lost' put: 1;
		at: 'reason' put: 'a ', anEntry kind asString, ' entry of ', anInteger printString, ' bytes, beyond a line''s ', limit printString;
		yourself.
	(anEntry kind == #codeChange and: [ anEntry filesFollow ]) ifTrue: [
		line at: 'sequence' put: anEntry sequence; at: 'files' put: 'follow' ].
	^ Json render: line
]

{ #category : #appending }
McpJournal >> close: aReason [
	"Close the journal with a last line saying why (J.3), synced; nothing is appended after it."
	| line |
	line := Dictionary new
		at: 'seq' put: seq;
		at: 'session' put: session;
		at: 'time' put: SystemClock wallMillis;
		at: 'unit' put: unit;
		at: 'kind' put: 'journalClosed';
		at: 'reason' put: aReason;
		yourself.
	[ size := host append: path line: (Json render: line), (String with: Character lf) sync: true ] on: Error do: [ :error | error return: nil ].
	closed := aReason
]

{ #category : #rendering }
McpJournal >> lineOf: anEntry [
	"anEntry's line, a JSON object's text (the class comment), or nil for a files entry whose code change I never saw."
	| line kind var lineSeq |
	kind := anEntry kind.
	lineSeq := seq.
	kind == #filesWritten ifTrue: [
		lineSeq := sequences removeKey: anEntry sequence ifAbsent: [ ^ nil ] ].
	line := Dictionary new.
	line
		at: 'seq' put: lineSeq;
		at: 'session' put: session;
		at: 'time' put: SystemClock wallMillis;
		at: 'unit' put: unit;
		at: 'kind' put: kind asString;
		at: 'workspace' put: (self handleOf: anEntry workspace);
		at: 'epoch' put: anEntry epoch.
	(#(#codeChange #filesWritten #evaluation #choice #testRun #installed) includes: kind) ifTrue: [ | writer |
		writer := self writerOf: anEntry.
		line at: 'writer' put: writer.
		(self clientOfWriter: writer) ifNotNil: [ :client | line at: 'client' put: client ] ].
	kind == #codeChange ifTrue: [
		line
			at: 'change' put: (self changeOf: anEntry change);
			at: 'prior' put: (ChangeJournal textOfState: anEntry prior);
			at: 'sequence' put: anEntry sequence;
			at: 'files' put: (anEntry filesFollow ifTrue: [ 'follow' ] ifFalse: [ #() ]).
		anEntry filesFollow ifTrue: [ sequences at: anEntry sequence put: lineSeq ] ].
	kind == #filesWritten ifTrue: [
		line
			at: 'sequence' put: anEntry sequence;
			at: 'files' put: (anEntry files collect: [ :each |
				Dictionary new
					at: 'path' put: each;
					at: 'sha256' put: ([ host writtenHashOf: each ] on: Error do: [ :error | error return: nil ]);
					yourself ]) asArray ].
	kind == #evaluation ifTrue: [
		line
			at: 'source' put: anEntry source;
			at: 'handles' put: anEntry handles;
			at: 'outcome' put: anEntry outcome asString;
			at: 'printed' put: anEntry printed;
			at: 'since' put: anEntry since ].
	kind == #choice ifTrue: [
		line
			at: 'choice' put: anEntry source;
			at: 'handles' put: anEntry handles;
			at: 'error' put: anEntry printed ].
	kind == #testRun ifTrue: [
		line
			at: 'selection' put: anEntry source;
			at: 'counts' put: anEntry counts;
			at: 'outcome' put: anEntry outcome asString ].
	kind == #installed ifTrue: [ line at: 'change' put: (self recordOf: anEntry change) ].
	kind == #gap ifTrue: [ line at: 'lost' put: anEntry lost ].
	(kind == #unitClosed or: [ kind == #recovered ]) ifTrue: [
		(Json parse: anEntry note) keysAndValuesDo: [ :key :value | line at: key put: value ] ].
	^ Json render: line
]

{ #category : #rendering }
McpJournal >> handleOf: anOriginOrNil [
	"anOriginOrNil when it is a workspace's handle — w and 16 hexadecimal digits —, else nil."
	(anOriginOrNil isKindOf: String) ifFalse: [ ^ nil ].
	(anOriginOrNil size = 17 and: [ anOriginOrNil first = $w ]) ifFalse: [ ^ nil ].
	^ ((anOriginOrNil copyFrom: 2 to: 17) allSatisfy: [ :each | '0123456789abcdef' includes: each ])
		ifTrue: [ anOriginOrNil ]
		ifFalse: [ nil ]
]

{ #category : #rendering }
McpJournal >> clientOfWriter: aWriterOrNil [
	"The Claude Code session of the workspace a writer word names — 'workspace w…', 'evaluation in workspace w…' — as the endpoint told me (client:ofWorkspace:), or nil (slice WS-MV7)."
	| word |
	word := SystemChange sessionWordOf: aWriterOrNil.
	(word notNil and: [ word beginsWith: 'workspace ' ]) ifFalse: [ ^ nil ].
	^ clients at: (word copyFrom: 11 to: word size) ifAbsent: [ nil ]
]

{ #category : #rendering }
McpJournal >> writerOf: anEntry [
	"Who made the entry: its own word, else — a change record the tools did not make, an entry whose maker named none — as ChangeJournal writerFor:throughTools: words it; 'recovery' for what a recovery installed again."
	anEntry writer isNil ifFalse: [ ^ anEntry writer ].
	anEntry kind == #installed ifTrue: [
		anEntry workspace = 'recovery' ifTrue: [ ^ 'recovery' ].
		^ ChangeJournal writerFor: (self handleOf: anEntry workspace) throughTools: false ].
	^ ChangeJournal writerFor: (self handleOf: anEntry workspace) throughTools: true
]

{ #category : #rendering }
McpJournal >> changeOf: aCodeChange [
	"A code change's request as the journal keeps it: its kind and the fields that remake it (ADR-021 C.1's values)."
	| kind change |
	kind := aCodeChange kind.
	change := Dictionary new at: 'kind' put: kind asString; yourself.
	kind == #methodSave ifTrue: [
		^ change
			at: 'className' put: aCodeChange className asString;
			at: 'side' put: aCodeChange side asString;
			at: 'source' put: aCodeChange source;
			at: 'category' put: (aCodeChange category ifNotNil: [ :each | each asString ]);
			yourself ].
	kind == #methodRemoval ifTrue: [
		^ change
			at: 'className' put: aCodeChange className asString;
			at: 'side' put: aCodeChange side asString;
			at: 'selector' put: aCodeChange selector asString;
			yourself ].
	kind == #classSave ifTrue: [
		^ change
			at: 'package' put: aCodeChange package asString;
			at: 'definition' put: aCodeChange definition;
			at: 'comment' put: aCodeChange comment;
			at: 'newVersion' put: aCodeChange newVersion == true;
			at: 'methods' put: (self methodsOf: aCodeChange);
			yourself ].
	kind == #classUpdate ifTrue: [
		change
			at: 'className' put: aCodeChange className asString;
			at: 'definition' put: aCodeChange definition;
			at: 'comment' put: aCodeChange comment.
		"The methods that came with other instance variables, and which of these only got another name; any other header change has neither and its line is as before."
		aCodeChange methods isEmpty ifFalse: [ change at: 'methods' put: (self methodsOf: aCodeChange) ].
		aCodeChange renamed ifNotNil: [ :pairs | | names |
			names := Dictionary new.
			pairs do: [ :pair | names at: (pair at: 1) asString put: (pair at: 2) asString ].
			change at: 'renamed' put: names ].
		^ change ].
	kind == #classRemoval ifTrue: [ ^ change at: 'className' put: aCodeChange className asString; yourself ].
	kind == #packageDefinition ifTrue: [
		change
			at: 'name' put: aCodeChange name asString;
			at: 'requires' put: (aCodeChange requires collect: [ :each | each asString ]) asArray;
			at: 'comment' put: aCodeChange comment.
		"A redefinition in place (slice WS-K42) says so; a definition's line is as before."
		aCodeChange redefines ifTrue: [ change at: 'redefines' put: true ].
		^ change ].
	kind == #packageRemoval ifTrue: [ ^ change at: 'name' put: aCodeChange name asString; yourself ].
	^ change
]

{ #category : #rendering }
McpJournal >> methodsOf: aClassChange [
	"The methods that came with a class's definition or change, each { side, source, category }, and one of a class below the changed one with its class: the key is left out elsewhere, where the host's reader takes none."
	^ (aClassChange methods collect: [ :triple |
		| item |
		item := Dictionary new
			at: 'side' put: (triple at: 1) asString;
			at: 'source' put: (triple at: 2);
			at: 'category' put: ((triple at: 3) ifNotNil: [ :each | each asString ]);
			yourself.
		(triple size > 3 and: [ aClassChange kind == #classUpdate and: [ (triple at: 4) ~~ aClassChange className ] ]) ifTrue: [ item at: 'class' put: (triple at: 4) asString ].
		item ]) asArray
]

{ #category : #rendering }
McpJournal >> recordOf: aSystemChange [
	"A change record the tools did not make, as the journal keeps it: its kind, class, side and selector, and an installed method's source and category, taken from the record's method, never from a lookup (J.3)."
	| record method |
	record := Dictionary new
		at: 'kind' put: aSystemChange kind asString;
		at: 'className' put: aSystemChange className asString;
		at: 'side' put: (aSystemChange side ifNotNil: [ :each | each asString ]);
		at: 'selector' put: (aSystemChange selector ifNotNil: [ :each | each asString ]);
		yourself.
	method := aSystemChange method.
	method isNil ifFalse: [
		record
			at: 'source' put: method sourceCode;
			at: 'category' put: (method category ifNotNil: [ :each | each asString ]) ].
	^ record
]
