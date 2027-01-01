"The staged-conformance statement of ManyTalk 0.11 (ADR-021 A.2 as ADR-022 A.3 and ADR-028 A.4
change it; spec §21.1, §21.4, §21.6, §34.1, §34.2) as tests, one or two per row, each proving the
rejection before effect the statement names and reading the image's own copy, StagedConformance
current:

- R-21.1-01, Level 0 off by default, behind manytalk --level0 and --level0=broad (ADR-022 A.3;
  ADR-028 A.4; slices WS-D8.1 and WS-D9.1): the record (a read-only value: version, stages 1 to
  6, and levelZero the session's mode — #disabled without the flag, #restricted with --level0 or
  --level0=restricted, #broad with --level0=broad, printOn: saying which), none of Level 0's
  classes a global, no application primitive — the diagnostics namespace's only selectors for it
  its readers and the predictor's reset (ADR-022 N.3; ADR-028 R.1), each declaring a primitive of
  Level 0, and none in the classes an application reaches the runtime through —, without the flag
  every count of RuntimeDiagnostics levelZero 0 (F.6: a session without the flag considers no
  candidate send) and under restricted Level 0 every count of the chain 0 (ADR-028 C.6, K.5:
  restricted never opens a chain); the command line's two forms, their one entry point, and the
  refusal of every other value are crates/manytalk/tests/statement.rs;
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
  notReadable with OwnershipError and never its contents, inspect.elements' pages too since
  WS-E9.2 (cut from 0.1) —, and server.cancelConnection, a control of the listener since WS-E8.4,
  answers unavailable without one and #notFound for a pid it does not hold, reaching no other
  process's context;
- R-21.1-09, condition waits: Transaction atomicWaiting: signals CapabilityUnavailable, inside a
  transaction and outside one, its block not evaluated;
- R-21.1-10, the paths and variants of §34.3 that ManyTalk uses, what it leaves out and what it does
  not meet yet, as three Arrays of Symbols that name nothing twice;
- R-21.1-11, finalizers: Object >> whenUnreachableDo: signals CapabilityUnavailable, whatever the
  receiver and the argument are, inside a transaction and outside one; nothing is registered.

Every test runs under both executors, without the flag, with manytalk --level0 and with
--level0=broad, and in the stage-6 gate's soak."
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
	A.2 lists; the version is the one manytalk --version prints (statement.rs checks the two).
	Its one fact of the session, levelZero, is the session's Level 0 mode (ADR-022 A.3; slice
	WS-D8.1): #disabled without manytalk --level0 and #restricted with it — read here from
	RuntimeDiagnostics levelZeroMode, which statement.rs holds to the flag under both executors —,
	and printOn: says which; every other field is the boot-time record's with or without the flag,
	stages 1 to 6 among them (stage 7 runs behind the flag, not in every execution). Since slice
	M9.0 (ADR-028 A.4) the mode is #broad under --level0=broad, printOn: saying so and naming
	neither of the other forms, as restricted's names neither of its own (slice WS-D9.1)."
	<conforms: 'R-21.1-01'>
	| statement mode |
	mode := RuntimeDiagnostics levelZeroMode.
	self assert: (#(#disabled #restricted #broad) includes: mode).
	statement := StagedConformance current.
	self assert: statement isValue.
	self assert: statement == StagedConformance current.
	self assert: '0.11.0' equals: statement version.
	self assert: #(1 2 3 4 5 6) equals: statement stages.
	self assert: mode equals: statement levelZero.
	self assert: #absent equals: statement replay.
	self assert: #refused equals: statement become.
	self assert: #primitiveTable equals: statement nativeIntegration.
	self assert: #notRun equals: statement describers.
	self assert: #quiescentOnly equals: statement persistedImages.
	self assert: #absent equals: statement parcels.
	self assert: #absent equals: statement debugger.
	self assert: #(#'macos-arm64' #'windows-x86_64') equals: statement platforms.
	self should: [ statement instVarAt: 1 put: 'changed' ] raise: ImmutableError.
	self assert: '0.11.0' equals: StagedConformance current version.
	self assert: (statement printString includesSubstring: '0.11.0').
	mode == #restricted ifTrue: [
		self assert: (statement printString includesSubstring: 'restricted Level 0 (--level0)').
		self deny: (statement printString includesSubstring: 'broader Level 0').
		self deny: (statement printString includesSubstring: 'Level 0 disabled') ].
	mode == #broad ifTrue: [
		self assert: (statement printString includesSubstring: 'broader Level 0 (--level0=broad)').
		self deny: (statement printString includesSubstring: 'restricted Level 0').
		self deny: (statement printString includesSubstring: 'Level 0 disabled') ].
	mode == #disabled ifTrue: [
		self assert: (statement printString includesSubstring: 'Level 0 disabled').
		self deny: (statement printString includesSubstring: 'restricted Level 0').
		self deny: (statement printString includesSubstring: 'broader Level 0') ]
]

{ #category : #tests }
StagedConformanceTest >> testTheStatementNamesItsPathsWhatItLeavesOutAndItsDeviations [
	"R-21.1-10 (Conformance; §34.3 'An implementation states which of these paths and which of their
	variants it uses'): the record names them, the facilities left out and, apart from them, the
	requirements not met yet; no name stands in two lists or twice in one, a used variant's path is
	used, and an unused variant is named as left out and not as a path. That the lists are the
	matrix's is tools/tests/test_spec_matrix.py's."
	<conforms: 'R-21.1-10'>
	| statement all |
	statement := StagedConformance current.
	#(#'internal retry' #'provisional execution' #'Level 0' #'inlining and helping'
		#'collection timing' #'resource-failure injection')
		do: [ :each | self assert: (statement paths includes: each) ].
	self assert: (statement paths includes: #'collection timing: transactional retention').
	self assert: (statement paths includes: #'collection timing: actor collection').
	self deny: (statement paths includes: #'collection timing: transactional clearing').
	self assert: (statement leftOut includes: #'transactional clearing').
	self assert: (statement leftOut includes: #'provisional execution: nested operations in a candidate').
	self assert: (statement leftOut includes: #'condition waits').
	self assert: (statement leftOut includes: #'replay').
	self assert: statement deviations notEmpty.
	all := OrderedCollection new.
	all addAll: statement paths; addAll: statement leftOut; addAll: statement deviations.
	self assert: all size equals: all asSet size.
	self assert: (all allSatisfy: [ :each | each isSymbol ])
]

{ #category : #tests }
StagedConformanceTest >> testLevelZeroIsOffByDefaultAndHasOneEntryPoint [
	"R-21.1-01 (§21.1, §21–26; ADR-022 A.1, A.3, N.3; ADR-028 A.2, A.4, R.1; slices WS-D8.1 and
	WS-D9.1): Level 0, in both its forms, is off by default and has one entry point, the session
	flag — manytalk --level0 (--level0=restricted) for restricted Level 0 (stage 7),
	--level0=broad for broader Level 0 (stage 8) —, whose forms and refusals statement.rs checks.
	No class of Level 0 — deferred references, segments and their chain, conditional views, the
	irrevocable prefix and its frontier, fallback — is a global: a deferred reference is never an
	object, and a segment is an execution strategy, no object either. No application primitive
	reaches it: Processor and Transaction understand no Level 0 selector, the diagnostics
	namespace's only selectors for it are its readers — levelZeroMode, levelZero and
	withoutLevelZeroDo: — and, once WS-L2.3 adds it, the predictor's reset resetLevelZeroPredictor
	(ADR-028 R.1), each declaring a primitive of Level 0, and the classes an application reaches
	the runtime through declare none (a bounded set of classes: a soaked test reads the smallest
	population its check needs, ADR-021's notes of slice K8). RuntimeDiagnostics levelZero answers
	the session's mode first, and the record agrees with it. Without the flag the session never
	considers a candidate send: every count of RuntimeDiagnostics levelZero is 0 (ADR-022 F.6,
	the flag-off invariance). Under restricted Level 0 the session never opens a chain: the
	chain's fifteen counts, segments to resolvedAtPickEnd, are 0 (ADR-028 C.6, K.5: restricted
	unchanged); under broad the counts are not asserted. The speculation the reference language
	performs without the flag is a closed-child family's (ADR-020 J), inside transactions."
	<conforms: 'R-21.1-01'>
	| mode record readers |
	#(#DeferredReference #Segment #Level0Chain #Chain #ConditionalView #IrrevocablePrefix #Frontier #LevelZero #Speculation #Fallback) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	readers := RuntimeDiagnostics class selectors select: [ :each |
		(each includesSubstring: 'levelZero') or: [ each includesSubstring: 'LevelZero' ] ].
	self assert: (readers allSatisfy: [ :each | #(#levelZero #levelZeroMode #withoutLevelZeroDo: #resetLevelZeroPredictor) includes: each ]).
	self assert: (readers includes: #levelZero).
	self assert: (readers includes: #levelZeroMode).
	readers do: [ :each |
		self assert: (((RuntimeDiagnostics class >> each) primitiveName ifNil: [ '' ]) beginsWith: 'level0') ].
	self deny: (RuntimeDiagnostics class selectors anySatisfy: [ :each | each includesSubstring: 'deferred' ]).
	self deny: (Processor respondsTo: #levelZero).
	self deny: (Processor respondsTo: #levelZeroMode).
	self deny: (Transaction respondsTo: #speculate:).
	{ Object. Behavior. Process. Processor class. BlockClosure. CompiledMethod. SystemDictionary. Transaction. Transaction class. RuntimeDiagnostics } do: [ :behavior |
		behavior selectors do: [ :selector |
			self deny: (((behavior >> selector) primitiveName ifNil: [ '' ]) beginsWith: 'level0') ] ].
	mode := RuntimeDiagnostics levelZeroMode.
	record := RuntimeDiagnostics levelZero.
	self assert: (#(#disabled #restricted #broad) includes: mode).
	self assert: 30 equals: record size.
	self assert: mode equals: record first.
	self assert: mode equals: StagedConformance current levelZero.
	self assert: (record allButFirst allSatisfy: [ :each | each isInteger and: [ each >= 0 ] ]).
	mode == #disabled ifTrue: [
		self assert: (record allButFirst allSatisfy: [ :each | each = 0 ]) ].
	mode == #restricted ifTrue: [
		self assert: ((record copyFrom: 16 to: 30) allSatisfy: [ :each | each = 0 ]) ]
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
	self assert: #(#kept) asArray equals: receiver asArray.
	self assert: 2 equals: argument size.
	self should: [ 3 become: 4 ] raise: Error.
	self assert: 3 + 4 equals: 7.
	self assert: #refused equals: StagedConformance current become
]

{ #category : #tests }
StagedConformanceTest >> testAWaitingTransactionIsRefusedBeforeEffect [
	"R-21.1-09 (§16.9.1): condition waits are a capability the statement leaves out, and
	Transaction atomicWaiting: signals CapabilityUnavailable — an Error of its own, neither
	MessageNotUnderstood nor TransactionEffectError — without evaluating its block: outside a
	transaction, inside one, where the attempt goes on and commits after handling it, and unhandled
	in one, which aborts and delivers the same class outside."
	<conforms: 'R-21.1-09'>
	| ran cell var answer |
	ran := OrderedCollection new.
	cell := SharedStorage size: 1 initial: #before.
	answer := [ Transaction atomicWaiting: [ ran add: #outside ] ] on: Error do: [ :e | e return: e class ].
	self assert: answer == CapabilityUnavailable.
	self deny: Transaction isActive.
	answer := Transaction atomic: [ | refused |
		refused := [ Transaction atomicWaiting: [ ran add: #inside ] ] on: Error do: [ :e | e return: e class ].
		cell at: 1 put: #committed.
		refused ].
	self assert: answer == CapabilityUnavailable.
	self assert: #committed equals: (cell at: 1).
	answer := [ Transaction atomic: [
		cell at: 1 put: #discarded.
		Transaction atomicWaiting: [ ran add: #unhandled ] ] ] on: Error do: [ :e | e return: e class ].
	self assert: answer == CapabilityUnavailable.
	self assert: #committed equals: (cell at: 1).
	self assert: ran isEmpty.
	self assert: (StagedConformance current leftOut includes: #'condition waits')
]

{ #category : #support }
StagedConformanceTest class >> registerFor: anObject calling: aCallable [
	"The class of what the registration of a finalizer signals."
	^ [ anObject whenUnreachableDo: aCallable. #registered ] on: Error do: [ :e | e return: e class ]
]

{ #category : #support }
StagedConformanceTest class >> refusalForADroppedObject: aCell in: aWeakArray [
	"The refusal of a finalizer that would write aCell, for a fresh object that only slot 1 of
	aWeakArray refers to once this method has returned."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| dropped |
		dropped := OrderedCollection new.
		aWeakArray at: 1 put: dropped.
		self registerFor: dropped calling: [ aCell at: 1 put: #ran ] asSafeCallable ]
]

{ #category : #tests }
StagedConformanceTest >> testARegistrationOfAFinalizerIsRefusedBeforeEffect [
	"R-21.1-11 (§28.4, 'Finalizer execution'): finalizers are a capability the statement leaves out.
	Every registration is refused with CapabilityUnavailable, 'whatever its arguments are': for an
	identity object, a value and nil, with a safe callable, with an ordinary block, which would be a
	BoundaryViolation where finalizers are provided, and with what is no callable. Inside a transaction
	the attempt goes on after handling the refusal, and commits. Nothing is registered: the callable
	does not run when a collection has cleared the object's weak reference."
	<conforms: 'R-21.1-11'>
	| cell weak answers |
	cell := SharedStorage size: 1 initial: #before.
	{ OrderedCollection new. 3. 'text'. nil. OrderedCollection } do: [ :receiver |
		{ [ 1 ] asSafeCallable. [ cell at: 1 put: #ran ]. nil. 7 } do: [ :callable |
			self assert: (StagedConformanceTest registerFor: receiver calling: callable) == CapabilityUnavailable ] ].
	answers := Transaction atomic: [ | first second |
		first := StagedConformanceTest registerFor: OrderedCollection new calling: [ 1 ] asSafeCallable.
		second := StagedConformanceTest registerFor: OrderedCollection new calling: [ cell at: 1 put: #ran ].
		cell at: 1 put: #committed.
		{ first. second } ].
	self assert: (answers allSatisfy: [ :each | each == CapabilityUnavailable ]).
	self assert: #committed equals: (cell at: 1).
	weak := WeakArray new: 1.
	self assert: (StagedConformanceTest refusalForADroppedObject: cell in: weak) == CapabilityUnavailable.
	3 timesRepeat: [ RuntimeDiagnostics collectGarbage. Processor yield ].
	self assert: (weak at: 1) isNil.
	self assert: #committed equals: (cell at: 1).
	self assert: (StagedConformance current leftOut includes: #'finalizers')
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
	inspect.fields, inspect.id and, since slice WS-E9.2 shipped its pages (D37, question 6, cut it
	from 0.1), inspect.elements, and none of its contents reaches a reply. server.cancelConnection
	(slice WS-E8.4) is a control of the listener over the connection tasks' cancellation
	capabilities, not a debug authority: a session no listener serves answers unavailable, and the
	listener's table cancels its own connection tasks only — a pid it does not hold, here this
	test's own process's, is #notFound, and nothing of that process is read or touched."
	<conforms: 'R-21.1-08'>
	| control envelope root session ref replies cancelReply |
	#(#DebugAuthority #Debugger #DebuggerSession) do: [ :name |
		self deny: (Smalltalk includesKey: name) ].
	self deny: (WebAssets paths anySatisfy: [ :path | path includesSubstring: 'debugger' ]).
	control := Actor spawn: ToolSessionInspectFixture with: (ActorSpec named: 'statementKeeper').
	envelope := ToolSessionInspectFixture argumentFor: [ Array with: #statementSecret with: 8 ].
	root := envelope root.
	control reference send: #keep: with: envelope.
	(control reference request: #yourself) value.
	connection := RecordingConnection new.
	session := ToolSession on: connection.
	ref := session handleFor: root.
	#('inspect.object' 'inspect.fields' 'inspect.id' 'inspect.elements') doWithIndex: [ :op :i |
		connection queue: '{"id": ' , i printString , ', "op": "' , op , '", "args": {"ref": ' , ref printString , '}}' ].
	session run.
	control close.
	replies := connection sentObjects.
	self assert: 4 equals: replies size.
	replies doWithIndex: [ :reply :i |
		self assert: i equals: (reply at: 'id').
		self assert: 'notReadable' equals: ((reply at: 'error') at: 'tag').
		self assert: 'OwnershipError' equals: ((reply at: 'error') at: 'reason') ].
	self deny: (connection sent anySatisfy: [ :text | text includesSubstring: 'statementSecret' ]).
	cancelReply := self replyTo: '{"id": 9, "op": "server.cancelConnection", "args": {"pid": 1}}'.
	self assert: 'unavailable' equals: ((cancelReply at: 'error') at: 'tag').
	Processor activeProcess name: 'statementCancelProbe'.
	self assert: #notFound equals: ((HttpServer on: 0 token: (SessionToken withText: 'probe')) cancelConnection: ConnectionTask activeProcessPid).
	self assert: #absent equals: StagedConformance current debugger
]
