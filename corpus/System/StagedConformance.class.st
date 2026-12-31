"I am the staged-conformance statement of this image as data (ADR-021 A.2; spec §21.1, §21.4,
§21.6, §34.1, §34.2): the read-only record StagedConformance current, a value built at boot and
sealed with the class side (ADR-014), so that a program — and StagedConformanceTest, the tests of
Conformance-Statement — can ask the image what it is. The normative text is the section 'The
staged-conformance statement of ManyTalk 0.11' of docs/maintain/conformance.md; README.md carries a pointer.

ManyTalk 0.11 is a staged implementation of the reference language: ManyTalk with Level 0
disabled (§21.1), which retains explicit concurrency, transactions, ownership, cancellation, logical
reflection and external-effect semantics. Every execution without manytalk --level0 is a reference
execution, so §21.4's refinement obligation holds by construction; with the flag the session runs
restricted Level 0 (stage 7), whose committed projection refines the reference language (ADR-022
A.3), and with --level0=broad broader Level 0 (stage 8; ADR-028 A.4): segments over the
continuation, coordinated release and recovery that preserve the irrevocable prefix, and fallback by
inline execution, its committed projection refining the reference language too. My fields, each a
Symbol, an Array of Symbols or Integers, or a String, name what 0.11 provides and what it leaves out,
each refusal tested by the row named (rows R-21.1-01 to R-21.1-11 of the conformance matrix).
Since the specification's revision of 2026-12-24 it does not claim full baseline conformance: what
the revision requires and the image does not meet yet is in deviations.

- version: the release version, '0.11.0' (ADR-021 G.2; the administrator's decision D259 and
  the integrator's D262) — the version manytalk --version
  prints; no primitive answers the binary's version in the image, so the record states it and
  crates/manytalk/tests/statement.rs checks the two agree;
- stages: the §34 stages the image implements under both executors, #(1 2 3 4 5 6);
- levelZero: the session's Level 0 mode (R-21.1-01; ADR-022 A.3) — off by default; one entry
  point, the session flag manytalk --level0, under which the session runs restricted Level 0
  (ADR-022; slices WS-L1.1 to WS-L1.6) and this field answers #restricted, #disabled without it;
  since slice M9.0 #broad under manytalk --level0=broad (ADR-028 A.2, A.4), broader Level 0's
  form, its chain of segments built by slice WS-L2.1; no class, no application primitive. The
  boot-time record says #disabled, and current answers it with this field replaced by
  RuntimeDiagnostics levelZeroMode's answer, the one fact of the statement that is the session's
  rather than the image's. The stage-7 rows of the matrix are restricted Level 0's (M8), passing
  behind the flag once the stage-7 gate runs them, the stage-8 rows broader Level 0's (M9),
  planned since slice WS-D9.1 and passing behind --level0=broad once the stage-8 gate runs them;
- replay: #absent (R-21.1-02; §32) — no manifest, no recording; manytalk run --replay and
  --record are usage errors (M10);
- become: #refused (R-21.1-03; §28.5) — Object >> become: is defined and refuses before effect
  with shouldNotImplement (M10, if ever);
- nativeIntegration: #primitiveTable (R-21.1-04; §30.1–30.3, §33.4) — the native surface is the
  primitive table alone (the rows of corpus/PRIMITIVES.md, each with an effect category); the
  external-effect primitives are sockets, the clock, entropy, fileRead under --assets-dir only,
  fileWrite under --sources-dir only — the opt-in grant of one directory to manytalk serve (D37,
  question 9), into which the browser's edits write the Tonel files of the loaded packages and
  nothing else —, and since 0.11, for manytalk run alone, a directory for data and signatures and
  secured connections with the keys that the command line names (ADR-T01, H5 and H8); no
  foreign-function call exists, and a method declaring an unknown <primitive:> runs its fallback
  body (M10);
- describers: #notRun (R-21.1-05; ADR-016 §4, §19.11) — a field declared #described is exported
  through its class's projection and a describer method is never sent; the header key
  #exportDescriber is refused by the Tonel reader as unknown, so no class declares one (when
  projections prove insufficient, ADR-016 §4);
- persistedImages: #quiescentOnly (R-21.1-06; §29, ADR-005) — the only image save is manytalk
  build's at the end of the boot phase, which fails while an actor is not idle or a shared region
  is live; no run-time save protocol exists (M10);
- parcels: #absent (R-21.1-07; §4.17–4.20 as a load mechanism, decision D9) — manytalk pack is
  refused with exit status 2, and nothing loads a parcel (M10);
- debugger: #absent (R-21.1-08; §31) — no debug authority, no context inspection or mutation of
  another process (§28.2); the tools' inspect.*, server.cancelConnection and
  server.cancelEvaluation reach no other process's context (M10);
- platforms: #(#'macos-arm64' #'windows-x86_64') — macOS on Apple Silicon and, since 0.2, Windows
  11 on x86_64 (ADR-024; the owner's decision D52), each with its archive and one image format, the
  same bytes on both; ARM64 Windows builds from source and is not tested, Linux builds from source
  and has no JIT (M10). The browser's tools and the MCP server listen on loopback alone; since 0.11
  manytalk run reaches the other addresses that --listen and --connect name, one by one, and no byte
  passes there before the connection is secured (ADR-008);
- paths, leftOut, deviations: array literals of Symbols (R-21.1-10; Conformance, §34.3) — the implementation
  paths and variants of §34.3 that ManyTalk uses; the optional facilities it does not provide and
  the variants it does not use; the requirements it does not meet yet. The last two are the names
  that the matrix's rows of stages 9 and 10 wait for (tools/tests/test_spec_matrix.py compares
  them); docs/maintain/conformance.md says for each what a program finds instead, and which idle actors the
  path 'collection timing: actor collection' takes: single ones and groups that refer only to one another
  (§4.12.4). Condition waits have an entry
  form to refuse: Transaction atomicWaiting: signals CapabilityUnavailable (R-21.1-09; §16.9.1). So
  have finalizers: Object >> whenUnreachableDo: signals it too (R-21.1-11; §28.4).

Four things the statement also says: of §27.6.10's exhaustion scenarios, row 6 (X-27.6.10-06) is
broader Level 0's, behind --level0=broad, so F-34.3-142 stays at stage 8; the withdrawn rows are
listed in docs/maintain/conformance.md by identifier with the revision that withdrew them; a class defined in
the image gets its local, dynamic and once bindings from facilities the declaration path allocates,
while a class-side initialize that stores a fresh identity object at run time is refused with
BoundaryViolation (ADR-021 C.3, C.8; ADR-011 E.3); and weak references (§28.4) are part of the
reference language (ADR-023), their structures holding strongly in region 0, shared storage, lent
regions and while their owner is inside a transaction attempt, nothing finalized (rows R-28.4-01 to
R-28.4-04)." Class { 	#name : #StagedConformance, 	#superclass : #ValueObject, 	#kind : #value,
	#fields : [ #version, #stages, #levelZero, #replay, #become, #nativeIntegration, #describers,
#persistedImages, #parcels, #debugger, #platforms, #paths, #leftOut, #deviations ],
	#classVars : [ 'Current' ], 	#category : 'System' }

{ #category : #'class initialization' }
StagedConformance class >> initialize [
	"Boot phase (ADR-014 §1): the statement of this image, a constant the boot phase seals. The
	facts are stated, not computed: no primitive answers the binary's version or its stages in
	the image (ADR-021 A.2, slice D7.1), and crates/manytalk/tests/statement.rs checks the record
	against manytalk --version."
	Current := self basicNew
		setVersion: '0.11.0'
		stages: #(1 2 3 4 5 6)
		levelZero: #disabled
		replay: #absent
		become: #refused
		nativeIntegration: #primitiveTable
		describers: #notRun
		persistedImages: #quiescentOnly
		parcels: #absent
		debugger: #absent
		platforms: #(#'macos-arm64' #'windows-x86_64')
		paths: #(
			#'internal retry'
			#'internal retry: unattributed discard'
			#'provisional execution'
			#'provisional execution: hypothetical summary'
			#'Level 0'
			#'Level 0: unprotected release'
			#'Level 0: segment-wide coordination'
			#'inlining and helping'
			#'collection timing'
			#'collection timing: transactional retention'
			#'collection timing: actor collection'
			#'resource-failure injection')
		leftOut: #(
			#'condition waits'
			#'image save and restore'
			#'finalizers'
			#'instance enumeration'
			#'replay'
			#'explicit migration'
			#'live shared lexical bindings'
			#'borrowed lexical bindings'
			#'cancellation of a scope child'
			#'nested subregions'
			#'homes of remote objects'
			#'kept waiting attempt'
			#'transactional clearing'
			#'provisional execution: nested operations in a candidate')
		deviations: #(
			#'layout change of existing instances'
			#'contexts of live activations only'
			#'protected runtime objects'
			#'validation of the whole transfer unit'
			#'direct shared allocation by children'
			#'waiting-access selection'
			#'transfer arguments'
			#'actor creation by transfer'
			#'region control of a new owner'
			#'selectors that isNested asks');
		complete
]

{ #category : #accessing }
StagedConformance class >> current [
	"The staged-conformance statement of this image (ADR-021 A.2), a read-only value, its
	levelZero field the session's mode as RuntimeDiagnostics levelZeroMode answers it (ADR-022
	A.3): the boot-time record itself without manytalk --level0, a copy of it with levelZero
	#restricted under the flag, #broad under --level0=broad (ADR-028 A.4) — the one fact of the
	statement that is the session's."
	| mode |
	mode := RuntimeDiagnostics levelZeroMode.
	mode == Current levelZero ifTrue: [ ^ Current ].
	^ Current withLevelZero: mode
]

{ #category : #initialization }
StagedConformance >> setVersion: aString stages: anArray levelZero: levelZeroSymbol replay: replaySymbol become: becomeSymbol nativeIntegration: nativeSymbol describers: describersSymbol persistedImages: imagesSymbol parcels: parcelsSymbol debugger: debuggerSymbol platforms: platformArray paths: pathArray leftOut: leftOutArray deviations: deviationArray [
	version := aString.
	stages := anArray.
	levelZero := levelZeroSymbol.
	replay := replaySymbol.
	become := becomeSymbol.
	nativeIntegration := nativeSymbol.
	describers := describersSymbol.
	persistedImages := imagesSymbol.
	parcels := parcelsSymbol.
	debugger := debuggerSymbol.
	platforms := platformArray.
	paths := pathArray.
	leftOut := leftOutArray.
	deviations := deviationArray
]

{ #category : #copying }
StagedConformance >> withLevelZero: aSymbol [
	"A completed copy of this record whose levelZero is aSymbol, every other field the same: how
	current states the session's Level 0 mode (ADR-022 A.3)."
	^ self class basicNew
		setVersion: version
		stages: stages
		levelZero: aSymbol
		replay: replay
		become: become
		nativeIntegration: nativeIntegration
		describers: describers
		persistedImages: persistedImages
		parcels: parcels
		debugger: debugger
		platforms: platforms
		paths: paths
		leftOut: leftOut
		deviations: deviations;
		complete
]

{ #category : #accessing }
StagedConformance >> version [
	"The release version, the one manytalk --version prints (ADR-021 G.2)."
	^ version
]

{ #category : #accessing }
StagedConformance >> stages [
	"The §34 stages implemented under both executors."
	^ stages
]

{ #category : #accessing }
StagedConformance >> levelZero [
	"The session's Level 0 mode in the record current answers (§21.1; R-21.1-01; ADR-022 A.3):
	#disabled without manytalk --level0, #restricted with it, #broad with --level0=broad (ADR-028
	A.4); the boot-time record's is #disabled."
	^ levelZero
]

{ #category : #accessing }
StagedConformance >> replay [
	"#absent: no manifest, no recording (§32; R-21.1-02)."
	^ replay
]

{ #category : #accessing }
StagedConformance >> become [
	"#refused: Object >> become: refuses before effect (§28.5; R-21.1-03)."
	^ become
]

{ #category : #accessing }
StagedConformance >> nativeIntegration [
	"#primitiveTable: the native surface is the primitive table alone (§30.1–30.3; R-21.1-04)."
	^ nativeIntegration
]

{ #category : #accessing }
StagedConformance >> describers [
	"#notRun: a #described field is exported through its class's projection (ADR-016 §4; R-21.1-05)."
	^ describers
]

{ #category : #accessing }
StagedConformance >> persistedImages [
	"#quiescentOnly: images are saved by manytalk build at the end of the boot phase, never at run time (§29; R-21.1-06)."
	^ persistedImages
]

{ #category : #accessing }
StagedConformance >> parcels [
	"#absent: manytalk pack is refused and nothing loads a parcel (R-21.1-07)."
	^ parcels
]

{ #category : #accessing }
StagedConformance >> debugger [
	"#absent: no debug authority, no context inspection or mutation of another process (§31, §28.2; R-21.1-08)."
	^ debugger
]

{ #category : #accessing }
StagedConformance >> platforms [
	"The platforms the release is built for, #(#'macos-arm64' #'windows-x86_64') since 0.2 (ADR-024)."
	^ platforms
]

{ #category : #accessing }
StagedConformance >> paths [
	"The implementation paths of §34.3, and their variants, that executions of ManyTalk can take: the
	implementation-path tests of these apply to it (R-21.1-10)."
	^ paths
]

{ #category : #accessing }
StagedConformance >> leftOut [
	"What the specification leaves to an implementation and ManyTalk does not provide: optional
	facilities, and the variants of a path that it does not use (R-21.1-10; stage 9 of the matrix)."
	^ leftOut
]

{ #category : #accessing }
StagedConformance >> deviations [
	"What the specification requires and ManyTalk does not meet yet (R-21.1-10; stage 10 of the
	matrix): while there are any, it does not claim full baseline conformance."
	^ deviations
]

{ #category : #printing }
StagedConformance >> printOn: aStream [
	"'ManyTalk 0.11.0 (the reference language, stages 1 to 6, Level 0 disabled)', or under
	manytalk --level0 '..., restricted Level 0 (--level0))' (ADR-022 A.3), under --level0=broad
	'..., broader Level 0 (--level0=broad))' (ADR-028 A.4)."
	aStream
		nextPutAll: 'ManyTalk ';
		nextPutAll: version;
		nextPutAll: ' (the reference language, stages ';
		print: stages first;
		nextPutAll: ' to ';
		print: stages last.
	levelZero == #restricted ifTrue: [ aStream nextPutAll: ', restricted Level 0 (--level0)' ].
	levelZero == #broad ifTrue: [ aStream nextPutAll: ', broader Level 0 (--level0=broad)' ].
	(levelZero == #restricted or: [ levelZero == #broad ]) ifFalse: [
		aStream
			nextPutAll: ', Level 0 ';
			nextPutAll: levelZero ].
	aStream nextPut: $)
]
