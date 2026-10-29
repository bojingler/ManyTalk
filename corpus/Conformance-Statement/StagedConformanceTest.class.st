"The staged-conformance statement of ManyTalk 0.1 (ADR-021 A.2; spec §21.1, §21.4, §21.6,
§34.1, §34.2) as tests, one or two per row, each proving the rejection before effect the statement
names and reading the image's own copy, StagedConformance current:

- R-21.1-01, Level 0 disabled without the session's flag: the record (a read-only value:
  version, stages 1 to 6, levelZero #disabled), none of Level 0's classes a global, and the
  diagnostics namespace's only selectors for it the two readers of the session's mode and counts
  (ADR-022 N.3, slice M8.0); the command line's --level0, the one entry point, off by default,
  and the refusal of its other forms are crates/manytalk/tests/statement.rs (WS-D8.1 rewrites
  this row's tests for the statement of 0.2, ADR-022 A.3);
- R-21.1-02, replay absent: no replay class or selector; --replay and --record are usage errors
  (statement.rs);
- R-21.1-03, public become: refused: Object >> become: is defined, signals shouldNotImplement's
  Error — not MessageNotUnderstood — and leaves the receiver and the argument as they were;
- R-21.1-04, native integration: a method compiled at run time with a primitive no table knows
  runs its body (StatementPrimitiveFixture), and no foreign-function surface is a global; that
  every primitive the image uses is implemented is statement.rs over manytalk inspect's report;
  the statement's fact that mt-net's file primitives are fileRead under --assets-dir and fileWrite
  under --sources-dir only, each confined to its one opt-in directory (the Tonel files of the
  loaded packages for fileWrite, D37 question 9), is the statement's text, which no test reads;
- R-21.1-05, describers: a #described field crosses a boundary as its class's projection and the
  would-be describer (StatementDescribedReport >> describeForExport, counting its runs in a
  shared probe cell) is never sent, under the descriptive delivery of StatementDescribedFailure;
- R-21.1-06, persisted images: no save protocol exists in the image; manytalk build's refusal to
  save while a shared region is live is crates/manytalk/tests/cli.rs;
- R-21.1-07, parcels: no parcel class or loader; manytalk pack's refusal is cli.rs;
- R-21.1-08, a debugger: no debug authority and no debugger asset; over a ToolSession on a
  RecordingConnection the inspector's operations read under the session task's own authority
  (WS-E8.3) — another principal's object, the retained alias of a unit an actor took, answers
  notReadable with OwnershipError and never its contents — and inspect.elements (cut from 0.1)
  and server.cancelConnection answer unavailable, the latter until WS-E8.4, reaching no other
  process's context.

Every test runs under both executors and in the stage-6 gate's soak."
Class {
	#name : #StagedConformanceTest,
	#superclass : #TestCase,
	#instVars : [ 'connection' ],
	#category : 'Conformance-Statement'
}

{ #category : #support }
StagedConformanceTest >> replyTo: aRequestString [
	"The one reply a ToolSession gives to aRequestString over a fresh RecordingConnection, which closes once its queue runs out (as ToolSessionTest >> replyTo: does)."
	connection := RecordingConnection new.
	connection queue: aRequestString.
	(ToolSession on: connection) run.
	^ connection sentObjects at: 1
]

{ #category : #tests }
StagedConformanceTest >> testTheImageCarriesTheStatement [
	"R-21.1-01: the image's copy of the statement is a read-only value with the fields ADR-021
	A.2 lists; the version is the one manytalk --version prints (statement.rs checks the two)."
	<conforms: 'R-21.1-01'>
	| statement |
	statement := StagedConformance current.
	self assert: statement isValue.
	self assert: statement == StagedConformance current.
	self assert: '0.1.0' equals: statement version.
	self assert: #(1 2 3 4 5 6) equals: statement stages.
	self assert: #disabled equals: statement levelZero.
	self assert: #absent equals: statement replay.
	self assert: #refused equals: statement become.
	self assert: #primitiveTable equals: statement nativeIntegration.
	self assert: #notRun equals: statement describers.
	self assert: #quiescentOnly equals: statement persistedImages.
	self assert: #absent equals: statement parcels.
	self assert: #absent equals: statement debugger.
	self assert: #(#'macos-arm64') equals: statement platforms.
	self should: [ statement instVarAt: 1 put: 'changed' ] raise: ImmutableError.
	self assert: '0.1.0' equals: StagedConformance current version.
	self assert: (statement printString includesSubstring: '0.1.0').
	self assert: (statement printString includesSubstring: 'Level 0 disabled')
]

{ #category : #tests }
StagedConformanceTest >> testLevelZeroHasNoEntryPoint [
	"R-21.1-01 (§21.1, §21–26): no class of Level 0 — deferred references, segments, conditional
	views, the irrevocable prefix, fallback — is a global, and the diagnostics namespace's only
	selectors for it are the two readers of the session's mode and counts (ADR-022 N.3, slice
	M8.0); the speculation 0.1 performs without the flag is a closed-child family's (ADR-020 J),
	inside transactions. The command line's --level0 is the one entry point, off by default
	(ADR-022 A.1; statement.rs). WS-D8.1 rewrites this test for the statement of 0.2 (A.3)."
	<conforms: 'R-21.1-01'>
	#(#DeferredReference #Segment #ConditionalView #IrrevocablePrefix #LevelZero #Speculation #Fallback) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	self assert: ((RuntimeDiagnostics class selectors select: [ :each | each includesSubstring: 'levelZero' ])
		allSatisfy: [ :each | #(#levelZero #levelZeroMode) includes: each ]).
	self deny: (RuntimeDiagnostics class selectors anySatisfy: [ :each | each includesSubstring: 'deferred' ]).
	self deny: (Processor respondsTo: #levelZero).
	self deny: (Transaction respondsTo: #speculate:).
	self assert: #disabled equals: StagedConformance current levelZero
]

{ #category : #tests }
StagedConformanceTest >> testReplayIsAbsent [
	"R-21.1-02 (§32): no manifest, no recording — no replay class is a global and neither
	Smalltalk nor Processor understands a replay or record selector; manytalk run --replay and
	--record are usage errors (statement.rs)."
	<conforms: 'R-21.1-02'>
	#(#Replay #ReplayManifest #ReplayRecorder #ReplayAdapter #Recording) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	#(#replay #replay: #replayFrom: #record #record: #startRecording #stopRecording) do: [ :selector |
		self deny: (Smalltalk respondsTo: selector).
		self deny: (Processor respondsTo: selector) ].
	self assert: #absent equals: StagedConformance current replay
]

{ #category : #tests }
StagedConformanceTest >> testBecomeRefusesBeforeEffect [
	"R-21.1-03 (§28.5): Object >> become: is defined and refuses with shouldNotImplement — an
	Error that is not MessageNotUnderstood — for an identity receiver and for a value; the
	receiver and the argument are as they were."
	<conforms: 'R-21.1-03'>
	| receiver argument var signalled |
	self assert: (Object includesSelector: #become:).
	receiver := OrderedCollection new.
	receiver add: #kept.
	argument := Array new: 2.
	signalled := nil.
	[ receiver become: argument ] on: Error do: [ :error |
		signalled := error.
		error return: nil ].
	self assert: signalled notNil.
	self deny: (signalled isKindOf: MessageNotUnderstood).
	self assert: (signalled messageText includesSubstring: 'not appropriate').
	self assert: receiver class == OrderedCollection.
	self assert: argument class == Array.
	self assert: #(#kept) equals: receiver asArray.
	self assert: 2 equals: argument size.
	self should: [ 3 become: 4 ] raise: Error.
	self assert: 3 + 4 equals: 7.
	self assert: #refused equals: StagedConformance current become
]

{ #category : #tests }
StagedConformanceTest >> testAnUnknownPrimitiveFallsIntoItsBody [
	"R-21.1-04 (§30.1–30.3, §33.4): a method compiled at run time that declares a primitive no
	table knows is installed, sent and runs its body — the native surface is the primitive table
	alone, and an unknown <primitive:> is no way past it. The method is removed again."
	<conforms: 'R-21.1-04'>
	| method |
	method := Compiler
		compile: 'answerFromTheBody
	"A primitive no table knows (ADR-021 A.2, R-21.1-04): the send runs this body."
	<primitive: #statementUnknownPrimitive>
	^ #body'
		in: StatementPrimitiveFixture
		classified: #probing.
	self assert: #answerFromTheBody equals: method selector.
	StatementPrimitiveFixture addSelector: #answerFromTheBody withMethod: method.
	[ self assert: #body equals: StatementPrimitiveFixture new answerFromTheBody ]
		ensure: [ StatementPrimitiveFixture removeSelector: #answerFromTheBody ].
	self deny: (StatementPrimitiveFixture includesSelector: #answerFromTheBody).
	self assert: #primitiveTable equals: StagedConformance current nativeIntegration
]

{ #category : #tests }
StagedConformanceTest >> testNoForeignFunctionSurfaceExists [
	"R-21.1-04 (§30.3, §33.4): no foreign-function or external-library class is a global; the
	external-effect primitives are mt-net's behind System's and Web-Server's classes. That every
	primitive the image uses is implemented is statement.rs over manytalk inspect's report."
	<conforms: 'R-21.1-04'>
	#(#ForeignFunction #ExternalLibrary #ExternalFunction #ExternalAddress #NativeCall #FFI) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	#(#callNative: #ffiCall: #loadLibrary:) do: [ :selector |
		self deny: (Smalltalk respondsTo: selector).
		self deny: (Object canUnderstand: selector) ].
	self assert: #primitiveTable equals: StagedConformance current nativeIntegration
]

{ #category : #tests }
StagedConformanceTest >> testADescribedFieldIsExportedThroughTheProjectionAndTheDescriberIsNeverSent [
	"R-21.1-05 (ADR-016 §4, §19.11): a failure field declared #described crosses the boundary
	of a future as the ProjectedDescription of its class's projection, and the would-be describer
	— which the probe shows to count its runs when sent directly — is never sent by the export."
	<conforms: 'R-21.1-05'>
	| probe failure description report |
	probe := SharedStorage size: 1 initial: 0.
	(StatementDescribedReport source: 'direct' probe: probe) describeForExport.
	self assert: 1 equals: (probe at: 1).
	failure := [ (StatementDescribedFailure report: (StatementDescribedReport source: 'exported' probe: probe)) signal: 'described' ] future.
	description := [ failure value. nil ] on: IndependentFailure do: [ :error | error description ].
	self assert: description notNil.
	self assert: description isDescriptive.
	self assert: #StatementDescribedFailure == description tag.
	report := description fieldAt: #report ifAbsent: [ nil ].
	self assert: report notNil.
	self assert: #StatementDescribedReport == report className.
	self assert: 'exported' equals: (report fieldAt: #source).
	self assert: 1 equals: (probe at: 1).
	self assert: #notRun equals: StagedConformance current describers
]

{ #category : #tests }
StagedConformanceTest >> testNoRunTimeImageSaveProtocolExists [
	"R-21.1-06 (§29; ADR-005): the only image save is manytalk build's at the end of the boot
	phase — its refusal while a shared region is live is crates/manytalk/tests/cli.rs, and an actor
	that is not idle refuses it too (mt-interp's actor persistence) —; the image has no save
	protocol: Smalltalk understands no snapshot or save selector and no image writer is a global."
	<conforms: 'R-21.1-06'>
	#(#snapshot #snapshot: #snapshotAs: #snapshotAndQuit #saveImage #saveImage: #save #saveAs: #saveImageAs: #writeImageTo:) do: [ :selector |
		self deny: (Smalltalk respondsTo: selector).
		self deny: (SystemDictionary canUnderstand: selector) ].
	#(#ImageWriter #ImageSaver #Snapshot) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	self assert: #quiescentOnly equals: StagedConformance current persistedImages
]

{ #category : #tests }
StagedConformanceTest >> testParcelsAreAbsent [
	"R-21.1-07 (§4.17–4.20 as a load mechanism; D9): no parcel class or loader is a global and
	nothing understands a parcel-loading selector — PackageManager (WS-C8.1) included once it
	exists; manytalk pack is refused with exit status 2 (cli.rs)."
	<conforms: 'R-21.1-07'>
	| selectors |
	selectors := #(#loadParcel: #loadParcelNamed: #loadParcelFrom: #pack #pack: #unpack: #parcelNamed:).
	#(#Parcel #ParcelLoader #ParcelBrowser #PackageLoader) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	selectors do: [ :selector | self deny: (Smalltalk respondsTo: selector) ].
	(Smalltalk at: #PackageManager ifAbsent: [ nil ]) ifNotNil: [ :manager |
		selectors do: [ :selector |
			self deny: (manager respondsTo: selector).
			self deny: (manager canUnderstand: selector) ] ].
	self assert: #absent equals: StagedConformance current parcels
]

{ #category : #tests }
StagedConformanceTest >> testToolsReachNoOtherProcessContext [
	"R-21.1-08 (§31, §28.2): no debug authority and no debugger asset exist, and no tool
	operation reaches another process's context. The inspector (slice WS-E8.3) reads under the
	session task's own authority: over a ToolSession on a RecordingConnection in this process,
	another principal's object — the retained alias of a unit an actor took, ToolSessionInspectFixture
	as the keeper (§4.2, §34.1; a process holds no reference to another process's owned storage
	outside a borrow) — answers notReadable with the reason OwnershipError for inspect.object,
	inspect.fields and inspect.id, and none of its contents reaches a reply. inspect.elements, cut
	from 0.1 (D37, question 6), answers unavailable. server.cancelConnection (slice WS-E8.4) is a
	control of the listener over the connection tasks' cancellation capabilities, not a debug
	authority: a session no listener serves answers unavailable, and the listener's table cancels
	its own connection tasks only — a pid it does not hold, here this test's own process's, is
	#notFound, and nothing of that process is read or touched."
	<conforms: 'R-21.1-08'>
	| control envelope root session ref replies cancelReply |
	#(#DebugAuthority #Debugger #DebuggerSession) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	self deny: (WebAssets paths anySatisfy: [ :path | path includesSubstring: 'debugger' ]).
	control := Actor spawn: ToolSessionInspectFixture with: (ActorSpec named: 'statementKeeper').
	envelope := TransferResult build: [ Array with: #statementSecret with: 8 ].
	root := envelope root.
	control reference send: #keep: with: envelope.
	(control reference request: #yourself) value.
	connection := RecordingConnection new.
	session := ToolSession on: connection.
	ref := session handleFor: root.
	#('inspect.object' 'inspect.fields' 'inspect.id') doWithIndex: [ :op :i |
		connection queue: '{"id": ' , i printString , ', "op": "' , op , '", "args": {"ref": ' , ref printString , '}}' ].
	session run.
	control close.
	replies := connection sentObjects.
	self assert: 3 equals: replies size.
	replies doWithIndex: [ :reply :i |
		self assert: i equals: (reply at: 'id').
		self assert: 'notReadable' equals: ((reply at: 'error') at: 'tag').
		self assert: 'OwnershipError' equals: ((reply at: 'error') at: 'reason') ].
	self deny: (connection sent anySatisfy: [ :text | text includesSubstring: 'statementSecret' ]).
	#('inspect.elements') doWithIndex: [ :op :i |
		| reply |
		reply := self replyTo: '{"id": ' , i printString , ', "op": "' , op , '", "args": {"ref": 1, "pid": 1}}'.
		self assert: i equals: (reply at: 'id').
		self assert: 'unavailable' equals: ((reply at: 'error') at: 'tag').
		self assert: (((reply at: 'error') at: 'text') includesSubstring: op) ].
	cancelReply := self replyTo: '{"id": 9, "op": "server.cancelConnection", "args": {"pid": 1}}'.
	self assert: 'unavailable' equals: ((cancelReply at: 'error') at: 'tag').
	Processor activeProcess name: 'statementCancelProbe'.
	self assert: #notFound equals: ((HttpServer on: 0 token: (SessionToken withText: 'probe')) cancelConnection: ConnectionTask activeProcessPid).
	self assert: #absent equals: StagedConformance current debugger
]
