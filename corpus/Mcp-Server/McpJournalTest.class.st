"Tests of the change journal's recorder and of what recovery's replays compare (ADR-035 J.3, J.4, J.5; slice WS-RJ1): McpJournal over a host of my own — I answer append:line:sync: and writtenHashOf: as SystemJournal does, keeping the lines and their sync flags — renders each entry of the seam as the journal's line, numbers them, pairs a code change with its files entry, closes a unit, stops, and closes the journal at its cap; ChangeJournal textOfState: and state:matches: write and compare a target's prior state; PackageManager refuses a replay whose target is no longer in the state it expects (McpEndpointFixture's mcpReplayProbe, removed again); ToolSession names its writer; and the endpoint without a journal answers the four tools of recovery as it should. The journal end to end, over the host's primitives and real files, is crates/manytalk/tests/journal.rs."
Class {
	#name : #McpJournalTest,
	#superclass : #TestCase,
	#instVars : [ 'lines', 'syncs', 'size' ],
	#category : 'Mcp-Server'
}

{ #category : #running }
McpJournalTest >> setUp [
	lines := OrderedCollection new.
	syncs := OrderedCollection new.
	size := 0
]

{ #category : #host }
McpJournalTest >> append: aPath line: aString sync: aBoolean [
	"The host's fileAppend, kept: the journal's size after the line."
	(aString last = Character lf) ifFalse: [ ^ self error: 'one line, ending in a line feed' ].
	lines add: (aString copyFrom: 1 to: aString size - 1).
	syncs add: aBoolean.
	size := size + aString utf8Encoded size.
	^ size
]

{ #category : #host }
McpJournalTest >> writtenHashOf: aPath [
	"The host's sourcesWritten: a hash for every path."
	^ 'ab' , aPath size printString
]

{ #category : #support }
McpJournalTest >> journalFrom: aSeq unit: aUnit cap: aCap [
	^ McpJournal on: '/project/build/journal/journal.jsonl' host: self session: '0123456789abcdef' seq: aSeq unit: aUnit size: 0 cap: aCap
]

{ #category : #support }
McpJournalTest >> line: anIndex [
	^ Json parse: (lines at: anIndex)
]

{ #category : #tests }
McpJournalTest >> testAChoiceIsALineOfTheJournal [
	"D243: what somebody chose for an evaluation that waited at its error, as the host's reader takes it: the choice, the handles that came with it, the error, the writer."
	| line |
	self assert: ((self journalFrom: 5 unit: 1 cap: 1000000) record: (ChangeJournalEntry
		choice: 'restart use with 7, handle 3'
		handles: 1
		failure: 'division by zero'
		epoch: 12
		workspace: 'w0123456789abcdef'
		writer: 'workspace w0123456789abcdef')).
	line := self line: 1.
	self assert: 'choice' equals: (line at: 'kind').
	self assert: 'restart use with 7, handle 3' equals: (line at: 'choice').
	self assert: 1 equals: (line at: 'handles').
	self assert: 'division by zero' equals: (line at: 'error').
	self assert: 'workspace w0123456789abcdef' equals: (line at: 'writer').
	self assert: #('choice' 'epoch' 'error' 'handles' 'kind' 'seq' 'session' 'time' 'unit' 'workspace' 'writer') asArray
		equals: line keys asSortedCollection asArray
]

{ #category : #tests }
McpJournalTest >> testEveryEntryIsALineOfTheJournalsForm [
	"Each kind of entry as the host's reader takes it (crates/manytalk/src/journal/read.rs): seq numbered from the record's, a files entry repeating its code change's, the unit going on after a unit's close, the writer named, the prior state as text; a unit's close and a stop synced, nothing else."
	| journal save change files evaluation installed closed stop |
	journal := self journalFrom: 41 unit: 3 cap: 1000000.
	save := MethodSave className: #Integer side: #instance source: 'isTiny ^ self < 3' category: #'*Shapes' epoch: nil.
	self assert: (journal record: (ChangeJournalEntry change: save prior: #absent sequence: 7 epoch: 12 workspace: 'w0123456789abcdef' writer: 'workspace w0123456789abcdef' filesFollow: true)).
	self assert: (journal record: (ChangeJournalEntry filesWritten: #('Shapes/Integer.extension.st') sequence: 7 epoch: 12 workspace: 'w0123456789abcdef' writer: 'workspace w0123456789abcdef')).
	self assert: (journal record: (ChangeJournalEntry evaluation: '3 + 4' handles: 0 outcome: #succeeded printString: '7' since: 12 epoch: 12 workspace: 'w0123456789abcdef' writer: 'workspace w0123456789abcdef')).
	self assert: (journal record: (ChangeJournalEntry installed: (SystemChange kind: #methodAdded className: #Integer side: #instance selector: #isHuge epoch: 13 method: (Compiler compile: 'isHuge ^ self > 1000' in: Integer classified: #'*Shapes')))).
	self assert: (journal record: (ChangeJournalEntry unitClosed: '{"manifest":"aa","files":8,"intents":["checkpoint"],"label":null}')).
	self assert: (journal record: ChangeJournalEntry stop).
	change := self line: 1.
	files := self line: 2.
	evaluation := self line: 3.
	installed := self line: 4.
	closed := self line: 5.
	stop := self line: 6.
	self assert: #(41 41 42 43 44 45) asArray equals: ((1 to: 6) collect: [ :each | (self line: each) at: 'seq' ]) asArray.
	self assert: #(3 3 3 3 3 4) asArray equals: ((1 to: 6) collect: [ :each | (self line: each) at: 'unit' ]) asArray.
	self assert: ((1 to: 6) allSatisfy: [ :each | ((self line: each) at: 'session') = '0123456789abcdef' ]).
	self assert: { false. false. false. false. true. true } equals: syncs asArray.
	self assert: 'codeChange' equals: (change at: 'kind').
	self assert: 'methodSave' equals: ((change at: 'change') at: 'kind').
	self assert: 'isTiny ^ self < 3' equals: ((change at: 'change') at: 'source').
	self assert: 'absent' equals: (change at: 'prior').
	self assert: 'follow' equals: (change at: 'files').
	self assert: 7 equals: (change at: 'sequence').
	self assert: 'workspace w0123456789abcdef' equals: (change at: 'writer').
	self assert: 'w0123456789abcdef' equals: (change at: 'workspace').
	self assert: 'Shapes/Integer.extension.st' equals: (((files at: 'files') at: 1) at: 'path').
	self assert: 'ab27' equals: (((files at: 'files') at: 1) at: 'sha256').
	self assert: 12 equals: (evaluation at: 'since').
	self assert: 'succeeded' equals: (evaluation at: 'outcome').
	self assert: 'isHuge ^ self > 1000' equals: ((installed at: 'change') at: 'source').
	self assert: 'evaluation' equals: (installed at: 'writer').
	self assert: #('checkpoint') asArray equals: (closed at: 'intents').
	self assert: 'stop' equals: (stop at: 'kind').
	self assert: #(46 4 false false) asArray equals: ((journal status) copyFrom: 1 to: 4)
]

{ #category : #tests }
McpJournalTest >> testAPackagesRedefinitionIsALineThatSaysSo [
	"Slice WS-K42 (ADR-035 K.4 item 3): a package's redefinition is the line of a packageDefinition whose change says redefines true — its requirements and comment whole —, a definition's line is as before; the replay of the line redefines again (McpEndpoint >> argumentsOfChange:), a definition's defines."
	| journal endpoint redefined defined |
	journal := self journalFrom: 1 unit: 1 cap: 1000000.
	self assert: (journal record: (ChangeJournalEntry change: (PackageDefinition name: #Shapes requires: #(#'Kernel-Objects') comment: 'c') prior: #absent sequence: 1 epoch: 5 workspace: 'w0123456789abcdef' writer: 'workspace w0123456789abcdef' filesFollow: false)).
	self assert: (journal record: (ChangeJournalEntry change: (PackageDefinition redefining: #Shapes requires: #() comment: nil) prior: #absent sequence: 2 epoch: 5 workspace: 'w0123456789abcdef' writer: 'workspace w0123456789abcdef' filesFollow: false)).
	defined := (self line: 1) at: 'change'.
	redefined := (self line: 2) at: 'change'.
	self assert: 'packageDefinition' equals: (defined at: 'kind').
	self deny: (defined includesKey: 'redefines').
	self assert: { 'packageDefinition'. true. #() asArray. nil } equals: { redefined at: 'kind'. redefined at: 'redefines'. (redefined at: 'requires') asArray. redefined at: 'comment' }.
	endpoint := McpEndpoint on: McpRecordingTransport new.
	self assert: { 'code.definePackage'. true } equals: { (endpoint argumentsOfChange: redefined) at: 1. ((endpoint argumentsOfChange: redefined) at: 2) at: 'redefine' }.
	self deny: (((endpoint argumentsOfChange: defined) at: 2) includesKey: 'redefine')
]

{ #category : #tests }
McpJournalTest >> testAHeaderChangesLineHasTheMethodsThatCameWithIt [
	"§28.3, D274: the line of other instance variables has the header after the change, the methods that
	came along and the names that only changed, and its replay makes the whole change again; a header change without methods has the
	line that it had."
	| journal endpoint plain grown arguments |
	journal := self journalFrom: 1 unit: 1 cap: 1000000.
	self assert: (journal record: (ChangeJournalEntry change: (ClassUpdate className: #TestCase definition: 'Class { #name : #TestCase }' comment: 'c') prior: #absent sequence: 1 epoch: 5 workspace: nil writer: 'mcp' filesFollow: false)).
	self assert: (journal record: (ChangeJournalEntry change: (ClassUpdate className: #TestCase definition: 'Class { #name : #TestCase, #instVars : [ ''more'' ] }' comment: nil methods: { { #instance. 'more ^ more'. #accessing }. { #class. 'one ^ 1'. nil } } renamed: { #less -> #more }) prior: #absent sequence: 2 epoch: 6 workspace: nil writer: 'mcp' filesFollow: false)).
	plain := (self line: 1) at: 'change'.
	grown := (self line: 2) at: 'change'.
	self assert: #('className' 'comment' 'definition' 'kind') asArray equals: plain keys asArray sorted.
	self assert: 'classUpdate' equals: (grown at: 'kind').
	self assert: { 'instance'. 'more ^ more'. 'accessing' } equals: (#('side' 'source' 'category') collect: [ :key | (grown at: 'methods') first at: key ]).
	endpoint := McpEndpoint on: McpRecordingTransport new.
	arguments := endpoint argumentsOfChange: grown.
	self assert: { 'code.defineClass'. 'SUnit'. 2 } equals: { arguments at: 1. (arguments at: 2) at: 'package'. ((arguments at: 2) at: 'methods') size }.
	self assert: 'more' equals: (((arguments at: 2) at: 'renamed') at: 'less').
	self assert: 0 equals: (((endpoint argumentsOfChange: plain) at: 2) at: 'methods') size.
	self assert: nil equals: (((endpoint argumentsOfChange: plain) at: 2) at: 'renamed')
]

{ #category : #tests }
McpJournalTest >> testAReplayedRedefinitionExpectsTheRecordsComment [
	"The review of slice WS-K42, n1: a package's prior state carries its requirements and its comment, so that a replayed redefinition — expecting the state its entry recorded — is refused as stale once the comment changed since, the record kept, and applied while the record is as the entry found it."
	| name |
	name := ('K42Replay', (Array new: 1) identityHash printString, 'x') asSymbol.
	PackageManager apply: (PackageDefinition name: name requires: #(#'Kernel-Objects') comment: 'Before.').
	[ | prior refused applied |
	prior := PackageManager stateTextOf: 'package ', name asString.
	self assert: (prior includesSubstring: '''Before.''').
	self assert: (prior includesSubstring: 'Kernel-Objects').
	PackageManager apply: (PackageDefinition redefining: name requires: #(#'Kernel-Objects') comment: 'Meanwhile.').
	refused := PackageManager apply: (PackageDefinition redefining: name requires: #(#'Kernel-Objects') comment: 'Replayed.') origin: nil writer: 'test' filesFollow: false expecting: prior ifRefused: [ :each | each ].
	self assert: refused isRefusal.
	self assert: #stale equals: refused tag.
	self assert: 'Meanwhile.' equals: (PackageManager packageNamed: name) comment.
	PackageManager apply: (PackageDefinition redefining: name requires: #(#'Kernel-Objects') comment: 'Before.').
	applied := PackageManager apply: (PackageDefinition redefining: name requires: #(#'Kernel-Objects') comment: 'Replayed.') origin: nil writer: 'test' filesFollow: false expecting: prior ifRefused: [ :each | each ].
	self deny: applied isRefusal.
	self assert: 'Replayed.' equals: (PackageManager packageNamed: name) comment ]
		ensure: [ PackageManager apply: (PackageRemoval name: name) ifRefused: [ :each | each ] ]
]

{ #category : #tests }
McpJournalTest >> testARefusedReplayShowsWhereTwoTextsDiffer [
	"A method's first line is the same as a rule, then and now: the refusal shows the first place at which the two differ."
	| save refusal long |
	save := [ :body :expected | PackageManager apply: (MethodSave className: #ToolSessionEditFixture side: #instance source: 'replayed', body category: #probe epoch: nil) origin: nil writer: 'test' filesFollow: false expecting: expected ifRefused: [ :each | each ] ].
	refusal := [ :before :after | | prior |
		save value: before value: nil.
		prior := PackageManager stateTextOf: 'method ToolSessionEditFixture instance replayed'.
		save value: after value: nil.
		(save value: ' ^ 3' value: prior) text ].
	long := (1 to: 200) inject: '' into: [ :text :each | text, 'a' ].
	[ | var text |
	text := refusal value: '
	"Two lines."
	^ 1' value: '
	"Two lines."
	^ 2'.
	self assert: (text includesSubstring: '; now: line 3: ').
	self assert: (text includesSubstring: '^ 1; now').
	self assert: (text includesSubstring: '^ 2. Replay').
	text := refusal value: '
	^ 1' value: '
	^ 1
	"More."'.
	self assert: (text includesSubstring: '; now: line 2: ').
	"A long line, from a little before the place."
	text := refusal value: ' ^ ''', long, '1''' value: ' ^ ''', long, '2'''.
	self assert: (text includesSubstring: 'aaa1''; now: line 1: aaa').
	"Two whose first lines tell them apart."
	text := refusal value: ' ^ 1' value: ' ^ 2'.
	self assert: (text includesSubstring: 'replayed ^ 1; now: ') ]
		ensure: [ (ToolSessionEditFixture includesSelector: #replayed) ifTrue: [ ToolSessionEditFixture privateRemoveSelector: #replayed ] ]
]

{ #category : #tests }
McpJournalTest >> testAFilesEntryWithoutItsCodeChangeIsNotWritten [
	"A files entry whose code change this recorder never saw (it was installed after the change) has no line to pair with: none is written, so that the reader's pairing holds."
	| journal |
	journal := self journalFrom: 1 unit: 0 cap: 1000000.
	self deny: (journal record: (ChangeJournalEntry filesWritten: #('Shapes/Square.class.st') sequence: 9 epoch: 1 workspace: nil writer: 'mcp')).
	self assert: lines isEmpty
]

{ #category : #tests }
McpJournalTest >> testAnEntryTooLargeForALineIsAGapItsFilesEntryPairsWith [
	"The review's m4: a code change whose line would pass the limit is a gap of one in its place, with its seq, still announcing its files entry, which follows with the same seq: the host's reader steps over it and the image's writes stay attributed."
	| journal save gap files |
	journal := self journalFrom: 5 unit: 1 cap: 1000000.
	journal lineLimit: 300.
	save := MethodSave className: #Integer side: #instance source: 'isTiny ^ self < 3 "', ((1 to: 40) inject: '' into: [ :text :each | text, 'padding ' ]), '"' category: #'*Shapes' epoch: nil.
	self assert: (journal record: (ChangeJournalEntry change: save prior: #absent sequence: 3 epoch: 9 workspace: nil writer: 'mcp' filesFollow: true)).
	self assert: (journal record: (ChangeJournalEntry filesWritten: #('Shapes/Integer.extension.st') sequence: 3 epoch: 9 workspace: nil writer: 'mcp')).
	gap := self line: 1.
	files := self line: 2.
	self assert: 'gap' equals: (gap at: 'kind').
	self assert: 1 equals: (gap at: 'lost').
	self assert: 'follow' equals: (gap at: 'files').
	self assert: 3 equals: (gap at: 'sequence').
	self assert: ((gap at: 'reason') includesSubstring: 'codeChange').
	self assert: 'filesWritten' equals: (files at: 'kind').
	self assert: (gap at: 'seq') equals: (files at: 'seq').
	self assert: 5 equals: (gap at: 'seq')
]

{ #category : #tests }
McpJournalTest >> testTheJournalClosesBeforeItsCap [
	"J.3: once a line would leave less than the reserve below the cap, the journal closes with a last line saying why, synced, and drops what follows; status says so."
	| journal entry var count status |
	journal := self journalFrom: 1 unit: 0 cap: McpJournal reserve + 2000.
	entry := ChangeJournalEntry evaluation: ((1 to: 30) inject: '' into: [ :text :each | text, '1234567890' ]) handles: 0 outcome: #succeeded printString: nil since: 1 epoch: 1 workspace: nil writer: 'mcp'.
	count := 0.
	[ journal record: entry ] whileTrue: [ count := count + 1 ].
	self assert: count > 0.
	self assert: 'journalClosed' equals: ((Json parse: lines last) at: 'kind').
	self assert: syncs last.
	status := journal status.
	self assert: (status at: 4).
	self assert: ((status at: 6) includesSubstring: 'recovery is down to the snapshots').
	self deny: (journal record: entry).
	self assert: count + 1 equals: lines size
]

{ #category : #tests }
McpJournalTest >> testAPriorStateHasOneText [
	"ChangeJournal textOfState: writes each state one way only, and state:matches: takes a method's source by its words."
	self assert: 'absent' equals: (ChangeJournal textOfState: #absent).
	self assert: 'unknown' equals: (ChangeJournal textOfState: nil).
	self assert: 'source:foo ^ 1' equals: (ChangeJournal textOfState: 'foo ^ 1').
	self assert: 'state:(#class #Foo 2 ''it''''s'' nil)' equals: (ChangeJournal textOfState: { #class. #Foo. 2. 'it''s'. nil }).
	self assert: (ChangeJournal state: 'source:isTiny ^ self < 3' matches: 'source:isTiny
	^ self < 3').
	self deny: (ChangeJournal state: 'source:isTiny ^ self < 3' matches: 'source:isTiny ^ self < 4').
	self deny: (ChangeJournal state: 'absent' matches: 'source:absent').
	self assert: (ChangeJournal state: 'state:(1 2)' matches: 'state:(1 2)')
]

{ #category : #tests }
McpJournalTest >> testAReplayExpectsItsTargetInThePriorState [
	"J.4 item 4: PackageManager applies a change that expects a prior state only while its target is in it, refusing it as stale — naming then and now — before any effect otherwise."
	| save var refusal var applied |
	save := MethodSave className: #McpEndpointFixture side: #instance source: 'mcpReplayProbe ^ 2' category: #probing epoch: nil.
	[ McpEndpointFixture addSelector: #mcpReplayProbe withMethod: (Compiler compile: 'mcpReplayProbe ^ 1' in: McpEndpointFixture classified: #probing).
	  refusal := PackageManager apply: save origin: nil writer: 'test' filesFollow: false expecting: 'source:mcpReplayProbe ^ 7' ifRefused: [ :each | each ].
	  self assert: refusal isRefusal.
	  self assert: #stale equals: refusal tag.
	  self assert: (refusal text includesSubstring: 'mcpReplayProbe ^ 7').
	  self assert: 1 equals: McpEndpointFixture new mcpReplayProbe.
	  applied := PackageManager apply: save origin: nil writer: 'test' filesFollow: false expecting: 'source:mcpReplayProbe
	^ 1' ifRefused: [ :each | each ].
	  self deny: applied isRefusal.
	  self assert: 2 equals: McpEndpointFixture new mcpReplayProbe ]
		ensure: [ (McpEndpointFixture includesSelector: #mcpReplayProbe) ifTrue: [ McpEndpointFixture removeSelector: #mcpReplayProbe ] ]
]

{ #category : #tests }
McpJournalTest >> testASessionNamesItsWriter [
	"D139: who made a change — an MCP workspace, a browser tab's session, the endpoint's own session for a call naming no workspace."
	| session |
	session := ToolSession on: nil.
	self assert: 'mcp' equals: session writer.
	session origin: 'w0123456789abcdef'.
	self assert: 'workspace w0123456789abcdef' equals: session writer.
	self assert: 'evaluation in workspace w0123456789abcdef' equals: (ChangeJournal writerFor: 'w0123456789abcdef' throughTools: false).
	self assert: 'tools' equals: (ChangeJournal writerFor: nil throughTools: true)
]

{ #category : #tests }
McpJournalTest >> testWithoutAJournalRecoverysToolsSaySo [
	"Without a project's journal (no sources writer, no host's grant): checkpoint answers no content and recording false, rewind_image and replay_entry are unavailable; the four tools are listed with their hints (checkpoint none since the review of slice WS-MC5)."
	| transport endpoint var answer var result var names |
	transport := McpRecordingTransport new.
	endpoint := McpEndpoint on: transport.
	endpoint start.
	[ endpoint receive: (Json render: (Dictionary new
		at: 'jsonrpc' put: '2.0'; at: 'id' put: 1; at: 'method' put: 'tools/call';
		at: 'params' put: (Dictionary new at: 'name' put: 'checkpoint'; at: 'arguments' put: (Dictionary new at: 'backgroundTasks' put: #(); yourself); at: '_meta' put: self meta; yourself);
		yourself)).
	  answer := (transport responseTo: 1) at: 'result'.
	  self assert: #() asArray equals: (answer at: 'content').
	  self assert: false equals: ((answer at: 'structuredContent') at: 'recording').
	  #('rewind_image' 'replay_entry') doWithIndex: [ :tool :index |
		endpoint receive: (Json render: (Dictionary new
			at: 'jsonrpc' put: '2.0'; at: 'id' put: index + 1; at: 'method' put: 'tools/call';
			at: 'params' put: (Dictionary new at: 'name' put: tool; at: 'arguments' put: (tool = 'replay_entry' ifTrue: [ Dictionary new at: 'seq' put: 3; yourself ] ifFalse: [ Dictionary new ]); at: '_meta' put: self meta; yourself);
			yourself)).
		result := (transport responseTo: index + 1) at: 'result'.
		self assert: true equals: (result at: 'isError').
		self assert: 'unavailable' equals: (((result at: 'structuredContent') at: 'error') at: 'tag') ].
	  names := (McpTools rows collect: [ :each | each at: 1 ]) asArray.
	  #('checkpoint' 'replay_entry' 'replay_unit' 'rewind_image') do: [ :each | self assert: (names includes: each) ].
	  "Since the review of slice WS-MC5 (N2) no hint: a labelled checkpoint closes a unit each time, so it is not idempotent."
	  self assert: ((McpTools rowNamed: 'checkpoint') at: 4) equals: #().
	  self assert: ((McpTools rowNamed: 'rewind_image') at: 4) equals: #(#destructive).
	  self deny: ((McpTools rowsFor: #read) anySatisfy: [ :each | (each at: 1) = 'rewind_image' ]) ]
		ensure: [ endpoint stop ]
]

{ #category : #support }
McpJournalTest >> meta [
	"The per-request _meta of a modern request (2026-07-28)."
	^ Dictionary new
		at: 'io.modelcontextprotocol/protocolVersion' put: '2026-07-28';
		at: 'io.modelcontextprotocol/clientCapabilities' put: Dictionary new;
		yourself
]

{ #category : #tests }
McpJournalTest >> testALineNamesTheClaudeCodeSessionOfItsWorkspace [
	"The administrator's decision D144 (slice WS-MV7): once the endpoint told me the Claude Code session that opened a workspace (client:ofWorkspace:, the first naming standing), every line whose writer is that workspace — its tools' change, its evaluation — carries client, which the host's reader hands to the next start (read.rs, last_writers); a line of another writer — a tab, a workspace nobody named — carries none."
	| journal save |
	journal := self journalFrom: 1 unit: 1 cap: 1000000.
	journal client: '8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10' ofWorkspace: 'w0123456789abcdef'.
	journal client: 'another-session' ofWorkspace: 'w0123456789abcdef'.
	journal client: 'no-handle' ofWorkspace: 'not a handle'.
	save := MethodSave className: #Integer side: #instance source: 'isTiny ^ self < 3' category: #'*Shapes' epoch: nil.
	self assert: (journal record: (ChangeJournalEntry change: save prior: #absent sequence: 1 epoch: 2 workspace: 'w0123456789abcdef' writer: 'workspace w0123456789abcdef' filesFollow: false)).
	self assert: (journal record: (ChangeJournalEntry evaluation: '3 + 4' handles: 0 outcome: #succeeded printString: '7' since: 2 epoch: 2 workspace: 'w0123456789abcdef' writer: 'evaluation in workspace w0123456789abcdef')).
	self assert: (journal record: (ChangeJournalEntry change: save prior: #absent sequence: 2 epoch: 3 workspace: nil writer: 'browser session 3' filesFollow: false)).
	self assert: (journal record: (ChangeJournalEntry change: save prior: #absent sequence: 3 epoch: 4 workspace: 'w00000000000000ab' writer: 'workspace w00000000000000ab' filesFollow: false)).
	self assert: '8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10' equals: ((self line: 1) at: 'client').
	self assert: '8d6e3a52-9c41-4f7e-b2a0-5e1d3c7f9a10' equals: ((self line: 2) at: 'client').
	self deny: ((self line: 3) includesKey: 'client').
	self deny: ((self line: 4) includesKey: 'client')
]
