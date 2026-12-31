"I am one entry of the change journal (ADR-035 J.3, J.9; slice WS-MC1a), what ChangeJournal record: hands its recorder: an immutable value, so I cross into a recorder actor or a recorder queue as data. kind says which of the journal's entries I am; the fields a kind does not use are nil.

- #codeChange (PackageManager's turn, after each apply that changed something): change, the CodeChange request (a MethodSave, MethodRemoval, ClassSave, ClassUpdate, ClassRemoval, PackageDefinition or PackageRemoval); prior, its target's state before the apply (PackageManager >> priorStateOf: — a method's source or #absent, a class's deciding parts, a package record — nil while no recorder is installed, when it is not read); epoch, the code-modification epoch after the change; sequence, the change's number the manager's turn assigns, one per change, which keys the files entry (a package change advances no epoch); workspace; files, #follow when the requester records the files its sources writer wrote in a #filesWritten entry of the same sequence number, or an empty Array when nothing is written for the change (no sources writer, a direct apply:) — so that a #follow without its files entry is always the crash between the two (the integrator's ruling within D122);
- #filesWritten (the session, once its sources writer answered): sequence and epoch, the code change's; files, the paths written relative to the sources root, possibly none; workspace;
- #evaluation (the session's evaluate, ToolSession >> evaluate:id:): source; handles, how many inspector handles were passed as the block's arguments (never their objects); outcome, #succeeded, #failed or #cancelled; printed, the value's print string or the failure's text cut at printStringLimit characters; epoch, the code-modification epoch when it ended; workspace;
- #choice (an evaluation that waited at its error and goes on as somebody chose; ToolSession >> journalChoice:handles:failure:, D243): source, the choice as text, restart useValue with 7; handles, how many handles came with it; printed, the error's text, cut; workspace; the evaluation's own entry follows when it ends;
- #testRun (the session's test runs, ToolSession >> journalTestRun:counts:outcome:, called by WS-MC2's test.run): source, the selection as text; counts, a read-only Array of { passed. failed. errors. skipped }; outcome; workspace;
- #installed (the MCP endpoint, for a change record the tools did not make): change, the SystemChange record itself — whose method gives an installation's source —; epoch, the record's; workspace, the record's origin;
- #gap (the MCP endpoint, for change records its feed missed): lost, how many; epoch, the code-modification epoch when the gap was read — the records themselves are not known, so a reader treats everything since the last entry before it as unknown;
- since slice WS-RJ1 (ADR-035 J.3, J.4, J.5), the endpoint's own: #unitClosed, a unit's close, note the JSON text of { manifest, files, intents, label } its snapshot and end intents give; #recovered, a recovery, note the JSON text of { to, reason, report }; and #stop, a clean stop. An #evaluation carries since, the code-modification epoch when it began, so that a reader tells an evaluation that changed code through a primitive, which announces nothing (J.9: the epoch advanced from since to epoch with no change entry between). A #codeChange, #filesWritten, #evaluation or #testRun entry names its writer — 'workspace w…' for an MCP workspace's call, 'browser session 3' for a browser tab's, 'mcp' for an MCP call naming no workspace, 'evaluation' (in workspace w…) for a change no tool asked for (ToolSession >> writer, ChangeJournal writerFor:throughTools:) —, so that recovery tells whose change is whose when several writers share one image (the administrator's decision D139); nil where the maker named none, and the recorder derives it from the workspace.

I define no =, hash or new of my own (spec §1.7.4); my factories build me over basicNew and complete."
Class {
	#name : #ChangeJournalEntry,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #workspace, #epoch, #change, #prior, #files, #source, #handles, #outcome, #printed, #counts, #sequence, #lost, #note, #since, #writer ],
	#category : 'System'
}

{ #category : #constants }
ChangeJournalEntry class >> printStringLimit [
	"How many characters of an evaluation's print string or failure text an entry keeps (ADR-035 J.3: cut at 1 000)."
	^ 1000
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> change: aCodeChange prior: aPriorState sequence: aSequence epoch: anEpoch workspace: aHandleOrNil filesFollow: aBoolean [
	"A #codeChange entry, its sequence number the manager's: files #follow when a files entry of the same sequence number follows, an empty Array when nothing is written for the change."
	^ self basicNew
		setKind: #codeChange workspace: aHandleOrNil epoch: anEpoch;
		setChange: aCodeChange prior: aPriorState files: (aBoolean == true ifTrue: [ #follow ] ifFalse: [ #() ]);
		setSequence: aSequence lost: nil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> change: aCodeChange prior: aPriorState sequence: aSequence epoch: anEpoch workspace: aHandleOrNil writer: aWriterOrNil filesFollow: aBoolean [
	"A #codeChange entry naming its writer (slice WS-RJ1)."
	^ self basicNew
		setKind: #codeChange workspace: aHandleOrNil epoch: anEpoch;
		setChange: aCodeChange prior: aPriorState files: (aBoolean == true ifTrue: [ #follow ] ifFalse: [ #() ]);
		setSequence: aSequence lost: nil;
		setWriter: aWriterOrNil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> filesWritten: somePaths sequence: aSequence epoch: anEpoch workspace: aHandleOrNil writer: aWriterOrNil [
	"A #filesWritten entry naming its writer (slice WS-RJ1)."
	^ self basicNew
		setKind: #filesWritten workspace: aHandleOrNil epoch: anEpoch;
		setChange: nil prior: nil files: (somePaths collect: [ :each | each asString ]) asArray asReadOnlyCopy;
		setSequence: aSequence lost: nil;
		setWriter: aWriterOrNil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> filesWritten: somePaths sequence: aSequence epoch: anEpoch workspace: aHandleOrNil [
	"A #filesWritten entry: the paths the sources writer wrote for the code change of aSequence, possibly none."
	^ self basicNew
		setKind: #filesWritten workspace: aHandleOrNil epoch: anEpoch;
		setChange: nil prior: nil files: (somePaths collect: [ :each | each asString ]) asArray asReadOnlyCopy;
		setSequence: aSequence lost: nil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> gap: anInteger epoch: anEpoch [
	"A #gap entry: anInteger change records the feed missed (a counting subscription's gap mark)."
	^ self basicNew
		setKind: #gap workspace: nil epoch: anEpoch;
		setSequence: nil lost: anInteger;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> evaluation: aSourceString handles: anInteger outcome: anOutcomeSymbol printString: aStringOrNil epoch: anEpoch workspace: aHandleOrNil [
	"An #evaluation entry: its source, the number of handles passed, its outcome (#succeeded, #failed, #cancelled) and its print string or failure text, cut; the epoch it began at unknown."
	^ self evaluation: aSourceString handles: anInteger outcome: anOutcomeSymbol printString: aStringOrNil since: nil epoch: anEpoch workspace: aHandleOrNil
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> evaluation: aSourceString handles: anInteger outcome: anOutcomeSymbol printString: aStringOrNil since: anEpochOrNil epoch: anEpoch workspace: aHandleOrNil [
	"An #evaluation entry, with since, the code-modification epoch when it began (slice WS-RJ1)."
	^ self evaluation: aSourceString handles: anInteger outcome: anOutcomeSymbol printString: aStringOrNil since: anEpochOrNil epoch: anEpoch workspace: aHandleOrNil writer: nil
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> evaluation: aSourceString handles: anInteger outcome: anOutcomeSymbol printString: aStringOrNil since: anEpochOrNil epoch: anEpoch workspace: aHandleOrNil writer: aWriterOrNil [
	"An #evaluation entry with since and its writer (slice WS-RJ1)."
	^ self basicNew
		setKind: #evaluation workspace: aHandleOrNil epoch: anEpoch;
		setSource: aSourceString handles: anInteger outcome: anOutcomeSymbol printed: (self cut: aStringOrNil) counts: nil;
		setNote: nil since: anEpochOrNil;
		setWriter: aWriterOrNil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> choice: aString handles: anInteger failure: aFailureText epoch: anEpoch workspace: aHandleOrNil writer: aWriterOrNil [
	"A #choice entry (D243): what somebody chose for an evaluation that waited at its error, the number of handles that came with it and the error's text, cut."
	^ self basicNew
		setKind: #choice workspace: aHandleOrNil epoch: anEpoch;
		setSource: (self cut: aString) handles: anInteger outcome: nil printed: (self cut: aFailureText) counts: nil;
		setWriter: aWriterOrNil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> unitClosed: aJsonText [
	"A #unitClosed entry (slice WS-RJ1; J.3, J.5): aJsonText, the JSON of { manifest, files, intents, label } — the snapshot's manifest hash and file count, the end intents that closed the unit, the label for the eye or null."
	^ self basicNew
		setKind: #unitClosed workspace: nil epoch: RuntimeDiagnostics codeModificationEpoch;
		setNote: aJsonText asString since: nil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> recovered: aJsonText [
	"A #recovered entry (slice WS-RJ1; J.4): aJsonText, the JSON of { to, reason, report } — the unit recovered to, crash or rewind, and the report."
	^ self basicNew
		setKind: #recovered workspace: nil epoch: RuntimeDiagnostics codeModificationEpoch;
		setNote: aJsonText asString since: nil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> stop [
	"A #stop entry: the endpoint stopped cleanly, so that the next start begins a new session (slice WS-RJ1)."
	^ self basicNew
		setKind: #stop workspace: nil epoch: RuntimeDiagnostics codeModificationEpoch;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> testRun: aSelectionString counts: someCounts outcome: anOutcomeSymbol epoch: anEpoch workspace: aHandleOrNil [
	"A #testRun entry: the selection as text, { passed. failed. errors. skipped } and the run's outcome."
	^ self basicNew
		setKind: #testRun workspace: aHandleOrNil epoch: anEpoch;
		setSource: aSelectionString handles: nil outcome: anOutcomeSymbol printed: nil counts: (someCounts isNil ifTrue: [ nil ] ifFalse: [ someCounts asArray asReadOnlyCopy ]);
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> testRun: aSelectionString counts: someCounts outcome: anOutcomeSymbol epoch: anEpoch workspace: aHandleOrNil writer: aWriterOrNil [
	"A #testRun entry naming its writer (slice WS-RJ1)."
	^ self basicNew
		setKind: #testRun workspace: aHandleOrNil epoch: anEpoch;
		setSource: aSelectionString handles: nil outcome: anOutcomeSymbol printed: nil counts: (someCounts isNil ifTrue: [ nil ] ifFalse: [ someCounts asArray asReadOnlyCopy ]);
		setWriter: aWriterOrNil;
		complete
]

{ #category : #'instance creation' }
ChangeJournalEntry class >> installed: aSystemChange [
	"An #installed entry for a change record PackageManager did not make: the record itself, its epoch and its origin, and since slice WS-MV1 its writer (SystemChange >> writer: 'evaluation in workspace w…', 'evaluation in browser session 3', or nil, where the recorder derives one) — what an evaluation changes through a code-modification primitive's own selector, which announces since WS-MV1 (ADR-035 K.2, J.9), reaches the journal so."
	^ self basicNew
		setKind: #installed workspace: aSystemChange origin epoch: aSystemChange epoch;
		setChange: aSystemChange prior: nil files: nil;
		setWriter: aSystemChange writer;
		complete
]

{ #category : #private }
ChangeJournalEntry class >> cut: aStringOrNil [
	"aStringOrNil cut at printStringLimit characters, ending with an ellipsis when cut."
	aStringOrNil isNil ifTrue: [ ^ nil ].
	aStringOrNil size <= self printStringLimit ifTrue: [ ^ aStringOrNil ].
	^ (aStringOrNil copyFrom: 1 to: self printStringLimit), '…'
]

{ #category : #'plain data' }
ChangeJournalEntry class >> isPlainEntry: anObject [
	"Whether anObject is an entry of my own class whose every field is plain data, each told by its class without a message to it (slice WS-MV6; the audit's group 9): its change a CodeChange of PackageManager's own classes of plain fields (PackageManager class >> isPlainChange:) or a SystemChange of plain data (SystemChange class >> plainRecordOf:), every other field nil, a Boolean, a number, a Symbol, a String or an Array of such (PackageManager class >> isPlainDeep:depth:) — so that the recorder, whose turns write the journal's file, runs no method of a program's own class."
	| var change |
	(SystemChange classOf: anObject) == self ifFalse: [ ^ false ].
	change := nil.
	1 to: self instanceVariableNames size do: [ :index | | value |
		value := anObject instVarAt: index.
		(self instanceVariableNames at: index) == #change
			ifTrue: [ change := value ]
			ifFalse: [ (PackageManager isPlainDeep: value depth: 6) ifFalse: [ ^ false ] ] ].
	change == nil ifTrue: [ ^ true ].
	(PackageManager isPlainChange: change) ifTrue: [ ^ true ].
	^ (SystemChange plainRecordOf: change) ~~ nil
]

{ #category : #initialization }
ChangeJournalEntry >> setKind: aKind workspace: aHandleOrNil epoch: anEpoch [
	kind := aKind.
	workspace := aHandleOrNil.
	epoch := anEpoch
]

{ #category : #initialization }
ChangeJournalEntry >> setChange: aChange prior: aPriorState files: someFiles [
	change := aChange.
	prior := aPriorState.
	files := someFiles
]

{ #category : #initialization }
ChangeJournalEntry >> setSequence: aSequence lost: anInteger [
	sequence := aSequence.
	lost := anInteger
]

{ #category : #initialization }
ChangeJournalEntry >> setWriter: aWriterOrNil [
	writer := aWriterOrNil isNil ifTrue: [ nil ] ifFalse: [ aWriterOrNil asString ]
]

{ #category : #initialization }
ChangeJournalEntry >> setNote: aStringOrNil since: anEpochOrNil [
	note := aStringOrNil.
	since := anEpochOrNil
]

{ #category : #initialization }
ChangeJournalEntry >> setSource: aString handles: anInteger outcome: anOutcome printed: aPrintString counts: someCounts [
	source := aString.
	handles := anInteger.
	outcome := anOutcome.
	printed := aPrintString.
	counts := someCounts
]

{ #category : #accessing }
ChangeJournalEntry >> kind [
	"#codeChange, #filesWritten, #evaluation, #choice, #testRun, #installed or #gap; the endpoint's #unitClosed, #recovered or #stop."
	^ kind
]

{ #category : #accessing }
ChangeJournalEntry >> writer [
	"Who made the change, the evaluation or the test run: 'workspace w…', 'browser session 3', 'mcp', 'evaluation …', or nil where its maker named none."
	^ writer
]

{ #category : #accessing }
ChangeJournalEntry >> note [
	"A #unitClosed's or #recovered's JSON text, or nil."
	^ note
]

{ #category : #accessing }
ChangeJournalEntry >> since [
	"An #evaluation's code-modification epoch when it began, or nil."
	^ since
]

{ #category : #accessing }
ChangeJournalEntry >> workspace [
	"The handle of the MCP workspace the entry was made for, or nil."
	^ workspace
]

{ #category : #accessing }
ChangeJournalEntry >> epoch [
	"The code-modification epoch: after a code change (which keys its files entry), of a change record, or when an evaluation or test run ended."
	^ epoch
]

{ #category : #accessing }
ChangeJournalEntry >> change [
	"A #codeChange's CodeChange request, an #installed entry's SystemChange record, or nil."
	^ change
]

{ #category : #accessing }
ChangeJournalEntry >> prior [
	"A #codeChange's prior state of its target, or nil."
	^ prior
]

{ #category : #accessing }
ChangeJournalEntry >> files [
	"A #filesWritten entry's paths; a #codeChange's #follow or empty Array; nil otherwise."
	^ files
]

{ #category : #testing }
ChangeJournalEntry >> filesFollow [
	"Whether a #codeChange announces a #filesWritten entry of its epoch."
	^ files == #follow
]

{ #category : #accessing }
ChangeJournalEntry >> source [
	"An evaluation's source, a choice's text, a test run's selection, or nil."
	^ source
]

{ #category : #accessing }
ChangeJournalEntry >> handles [
	"How many inspector handles an evaluation or a choice passed, or nil."
	^ handles
]

{ #category : #accessing }
ChangeJournalEntry >> outcome [
	"#succeeded, #failed or #cancelled for an evaluation or a test run, or nil."
	^ outcome
]

{ #category : #accessing }
ChangeJournalEntry >> printed [
	"An evaluation's print string or failure text, or the text of the error a choice answered, cut, or nil."
	^ printed
]

{ #category : #accessing }
ChangeJournalEntry >> sequence [
	"A #codeChange's sequence number, the manager's, or its #filesWritten entry's; nil otherwise."
	^ sequence
]

{ #category : #accessing }
ChangeJournalEntry >> lost [
	"A #gap's count of the change records the feed missed, or nil."
	^ lost
]

{ #category : #accessing }
ChangeJournalEntry >> counts [
	"A test run's { passed. failed. errors. skipped }, or nil."
	^ counts
]

{ #category : #printing }
ChangeJournalEntry >> printOn: aStream [
	aStream nextPutAll: 'a ChangeJournalEntry('; print: kind; nextPutAll: ' epoch '; print: epoch.
	workspace isNil ifFalse: [ aStream nextPutAll: ' '; nextPutAll: workspace ].
	aStream nextPut: $)
]
