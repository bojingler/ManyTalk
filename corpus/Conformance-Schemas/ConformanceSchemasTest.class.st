"Conformance tests for escape schemas and the trusted encoder (spec §19.11; ADR-011 F) through
FailureDescription class >> of: (the encoder) and FailureDescription >> reconstruct (typed
delivery): tag identity (F-34.3-173), schemaless subclasses (174), extraction without running
methods of the exception (175), reconstruction without constructors (176), typed delivery caught
by class with its payload (177), omissions (178), complete value payloads and the admissibility
of embedded references (179), descriptive delivery and truncation (182), bounded causal chains
(183), fresh non-resumable reconstructions (185), the immutability of an established schema and
its survival of code edits and rebinding (186), and repeated outcome observations exposing safe
records rather than the producer's exception (188, through a future: awaitOutcome for the data
and value for the control-delivering reconstruction, §19.11.10; ADR-011 F.3). Every test passes
since M2 round 2 but F-34.3-186's layout-change leg, which ADR-011 F.2 appended to M7 (ADR-021 C.5,
I; slice WS-D7.2): a value class defined through PackageManager, a field added to its #fields —
refused as an ordinary header change (a ClassUpdate), routed to a new class with a fresh
descriptor and domain as a new version, the name rebound, the old value keeping its class,
descriptor, domain and hash. It skips, naming WS-C8.2, while the manager answers unavailable for
class definitions."
Class {
	#name : #ConformanceSchemasTest,
	#superclass : #TestCase,
	#category : 'Conformance-Schemas'
}

{ #category : #tests }
ConformanceSchemasTest >> testSameTagNameDistinctTagIdentity [
	<conforms: 'F-34.3-173'>
	| schemaA schemaB dA dB var caught |
	schemaA := ExceptionEscapeSchema for: ConformanceTwinA.
	schemaB := ExceptionEscapeSchema for: ConformanceTwinB.
	self assert: schemaA tagName == #Twin.
	self assert: schemaB tagName == #Twin.
	self assert: schemaA tagIdentity == schemaA.
	self deny: schemaA tagIdentity == schemaB tagIdentity.
	dA := FailureDescription of: (ConformanceTwinA new messageText: 'a'; yourself).
	dB := FailureDescription of: (ConformanceTwinB new messageText: 'b'; yourself).
	self assert: dA tag == #Twin.
	self assert: dB tag == #Twin.
	self assert: dA schema == schemaA.
	self assert: dB schema == schemaB.
	self deny: dA schema == dB schema.
	self assert: dA isTyped.
	self assert: dA className == #ConformanceTwinA.
	self assert: dA reconstruct class == ConformanceTwinA.
	self assert: dB reconstruct class == ConformanceTwinB.
	"Only the handler on the right class catches the reconstruction."
	caught := [ [ dA reconstruct signal ] on: ConformanceTwinB do: [ :e | #wrong ] ] on: ConformanceTwinA do: [ :e | #right ].
	self assert: caught == #right.
	caught := [ dB reconstruct signal ] on: ConformanceTwinB do: [ :e | e messageText ].
	self assert: caught equals: 'b'
]

{ #category : #tests }
ConformanceSchemasTest >> testSubclassWithoutSchemaIsDeliveredDescriptively [
	<conforms: 'F-34.3-174'>
	| d caught |
	self assert: (ExceptionEscapeSchema for: ConformanceSchemaless) isNil.
	self assert: (ExceptionEscapeSchema for: ConformanceTwinA) notNil.
	d := FailureDescription of: (ConformanceSchemaless new messageText: 'sub'; yourself).
	self assert: d isDescriptive.
	self assert: d tag == #ConformanceSchemaless.
	self assert: d className == #ConformanceSchemaless.
	self assert: d schema isNil.
	self assert: d fields isNil.
	self assert: d messageText equals: 'sub'.
	self assert: d reconstruct isNil.
	"Delivered as IndependentFailure: the superclass handler does not catch it."
	caught := [ [ (IndependentFailure on: d) signal ] on: ConformanceTwinA do: [ :e | #wrong ] ] on: IndependentFailure do: [ :e | e tag ].
	self assert: caught == #ConformanceSchemaless
]

{ #category : #tests }
ConformanceSchemasTest >> testExtractionRunsNoMethodOfTheException [
	<conforms: 'F-34.3-175'>
	| ex d |
	ex := ConformanceNoisyFailure new setPayload: 'stored'; yourself.
	ConformanceNoisyFailure resetLog.
	d := FailureDescription of: ex.
	"The encoder read the fields by position: no accessor, printer, = or hash ran."
	self assert: ConformanceNoisyFailure touches equals: 0.
	self assert: (d fieldAt: #payload ifAbsent: [ nil ]) equals: 'stored'.
	self assert: d messageText isNil.
	self assert: d isTyped.
	self assert: d reconstruct class == ConformanceNoisyFailure.
	self assert: ConformanceNoisyFailure touches equals: 0.
	ex payload.
	self assert: ConformanceNoisyFailure touches equals: 1
]

{ #category : #tests }
ConformanceSchemasTest >> testReconstructionRunsNoConstructor [
	<conforms: 'F-34.3-176'>
	| ex d r |
	ConformanceCountingFailure resetLog.
	ex := ConformanceCountingFailure new.
	self assert: ConformanceCountingFailure creations equals: 1.
	self assert: ConformanceCountingFailure initializations equals: 1.
	d := FailureDescription of: ex.
	r := d reconstruct.
	self assert: r class == ConformanceCountingFailure.
	self deny: r == ex.
	self assert: ConformanceCountingFailure creations equals: 1.
	self assert: ConformanceCountingFailure initializations equals: 1
]

{ #category : #tests }
ConformanceSchemasTest >> testTypedReconstructionIsCaughtByClassWithPayload [
	<conforms: 'F-34.3-177'>
	| d var caught |
	d := FailureDescription of: (ConformanceValidationFailure new setCode: 42; messageText: 'bad'; yourself).
	self assert: d isTyped.
	self assert: (d fieldAt: #code ifAbsent: [ nil ]) equals: 42.
	caught := [ d reconstruct signal ] on: ConformanceValidationFailure do: [ :e | e code ].
	self assert: caught equals: 42.
	caught := [ d reconstruct signal ] on: ConformanceValidationFailure do: [ :e | e messageText ].
	self assert: caught equals: 'bad'.
	caught := [ d reconstruct signal ] on: Error do: [ :e | e class ].
	self assert: caught == ConformanceValidationFailure
]

{ #category : #tests }
ConformanceSchemasTest >> testNumbersOfEveryKindAreScalarPayloads [
	"#scalar admits every representation of the numeric domain (§1.8.4): a ScaledDecimal code
	crosses as itself, its scale kept, as a SmallInteger, a LargeInteger, a Fraction and a Float
	do, rather than being dropped as inadmissible (the administrator's decision D175)."
	{ 42. SmallInteger maxVal + 1. 3 / 4. 1.5. 1.50s2 } do: [ :each |
		| d caught |
		d := FailureDescription of: (ConformanceValidationFailure new setCode: each; messageText: 'bad'; yourself).
		caught := [ d reconstruct signal ] on: ConformanceValidationFailure do: [ :e | e code ].
		self assert: (d fieldAt: #code ifAbsent: [ nil ]) = each description: each printString.
		self assert: caught = each description: each printString.
		self assert: caught class == each class description: each printString.
		self assert: caught printString equals: each printString ]
]

{ #category : #tests }
ConformanceSchemasTest >> testOmittedFieldIsReconstructedAsDefault [
	<conforms: 'F-34.3-178'>
	| owned ex d r |
	owned := OrderedCollection new.
	ex := ConformanceValidationFailure new setCode: 1 working: owned; yourself.
	d := FailureDescription of: ex.
	self assert: d isTyped.
	self assert: d isOmitted.
	"The omitted field was never read and the description references nothing of it."
	self assert: (d fieldAt: #workingObject ifAbsent: [ #absent ]) == #absent.
	self assert: (d fieldAt: #code ifAbsent: [ nil ]) equals: 1.
	self assert: (d fields allSatisfy: [ :pair | (pair at: 2) ~~ owned ]).
	r := d reconstruct.
	self assert: r workingObject isNil.
	self assert: r code equals: 1
]

{ #category : #tests }
ConformanceSchemasTest >> testValuePayloadSurvivesWithNonKeyField [
	<conforms: 'F-34.3-179'>
	| note ex var d r shared |
	note := ConformanceNoteValue key: 1 note: 'x'.
	ex := ConformanceValueCarrier new setNote: note; yourself.
	d := FailureDescription of: ex.
	self assert: d isTyped.
	r := d reconstruct.
	self assert: r note class == ConformanceNoteValue.
	self assert: r note note equals: 'x'.
	self assert: r note = note.
	"A value payload embedding a process-owned identity reference is not faithful: the export
	falls back to descriptive delivery with the field omitted (§19.11.6)."
	d := FailureDescription of: (ConformancePayloadFailure new setPayload: 1 -> OrderedCollection new reference: nil items: #(); yourself).
	self assert: d isDescriptive.
	self assert: d isOmitted.
	self assert: d reconstruct isNil.
	"A surviving reference must pass the boundary, a bounded sequence of admissible elements is
	copied read-only, and an owned reference or a mutable sequence makes the export descriptive."
	shared := SharedStorage size: 1 initial: nil.
	d := FailureDescription of: (ConformancePayloadFailure new setPayload: 1 -> 2 reference: shared items: #(1 2 3); yourself).
	self assert: d isTyped.
	self deny: d isOmitted.
	self assert: (d fieldAt: #payload ifAbsent: [ nil ]) equals: 1 -> 2.
	self assert: (d fieldAt: #reference ifAbsent: [ nil ]) == shared.
	self assert: (d fieldAt: #items ifAbsent: [ nil ]) equals: #(1 2 3) asArray.
	self assert: (d fieldAt: #items ifAbsent: [ nil ]) isReadOnly.
	self assert: d reconstruct reference == shared.
	d := FailureDescription of: (ConformancePayloadFailure new setPayload: 1 -> 2 reference: OrderedCollection new items: #(); yourself).
	self assert: d isDescriptive.
	self assert: d isOmitted.
	d := FailureDescription of: (ConformancePayloadFailure new setPayload: 1 -> 2 reference: nil items: (Array new: 2); yourself).
	self assert: d isDescriptive.
	self assert: d isOmitted.
	"A sequence is an Array: another completed value is none, whose slots would arrive as its
	elements — an Interval's first, last and step."
	{ 1 to: 5 by: 2. 3 @ 4. 1 / 2. #key -> 7. 'text'. 7 } do: [ :each |
		d := FailureDescription of: (ConformancePayloadFailure new setPayload: 1 -> 2 reference: nil items: each; yourself).
		self assert: d isDescriptive description: each printString.
		self assert: #none equals: (d fieldAt: #items ifAbsent: [ #none ]) ].
	d := FailureDescription of: (ConformancePayloadFailure new setPayload: 1 -> 2 reference: nil items: (1 to: 5 by: 2) asArray asReadOnlyCopy; yourself).
	self assert: d isTyped.
	self assert: { 1. 3. 5 } equals: (d fieldAt: #items ifAbsent: [ nil ])
]

{ #category : #tests }
ConformanceSchemasTest >> testDescriptiveSchemaDeliversTheTag [
	<conforms: 'F-34.3-182'>
	| var d caught var text |
	d := FailureDescription of: (ConformanceDescriptiveFailure new messageText: 'm'; yourself).
	self assert: d isDescriptive.
	self assert: d tag == #Described.
	self assert: d schema == (ExceptionEscapeSchema for: ConformanceDescriptiveFailure).
	self assert: d messageText equals: 'm'.
	self assert: d reconstruct isNil.
	"Delivered as IndependentFailure carrying the tag; a handler on the class does not catch."
	caught := [ [ (IndependentFailure on: d) signal ] on: ConformanceDescriptiveFailure do: [ :e | #wrong ] ]
		on: IndependentFailure
		do: [ :e | e isDescriptive ifTrue: [ e tag ] ifFalse: [ #typed ] ].
	self assert: caught == #Described.
	"Truncation is marked, never silent."
	text := 'abcdefghij'.
	10 timesRepeat: [ text := text , text ].
	d := FailureDescription of: (ConformanceDescriptiveFailure new messageText: text; yourself).
	self assert: d isTruncated.
	self assert: d messageText size < text size.
	self assert: (text beginsWith: d messageText)
]

{ #category : #tests }
ConformanceSchemasTest >> testCausalChainIsBounded [
	<conforms: 'F-34.3-183'>
	| e2 e3 e4 e5 root var d a b |
	e5 := Error new messageText: 'five'; yourself.
	e4 := Error new messageText: 'four'; cause: e5; yourself.
	e3 := Error new messageText: 'three'; cause: e4; yourself.
	e2 := Error new messageText: 'two'; cause: e3; yourself.
	root := ConformanceChainFailure new messageText: 'one'; cause: e2; yourself.
	"causalLimit 2: the first two causes are encoded, the rest is cut and marked."
	d := FailureDescription of: root.
	self assert: d causes size equals: 2.
	self assert: d isTruncated.
	self assert: (d causes at: 1) messageText equals: 'two'.
	self assert: (d causes at: 2) messageText equals: 'three'.
	self assert: (d causes at: 1) tag == #Error.
	self assert: (d causes at: 1) causes isEmpty.
	"A short chain is complete."
	d := FailureDescription of: (ConformanceChainFailure new cause: e5; yourself).
	self assert: d causes size equals: 1.
	self deny: d isTruncated.
	self assert: (FailureDescription of: Error new) causes isEmpty.
	"A cycle is cut by identity and marked; the encoder terminates."
	a := ConformanceChainFailure new messageText: 'a'; yourself.
	b := Error new messageText: 'b'; cause: a; yourself.
	a cause: b.
	d := FailureDescription of: a.
	self assert: d causes size equals: 1.
	self assert: d isTruncated.
	self assert: (d causes at: 1) messageText equals: 'b'
]

{ #category : #tests }
ConformanceSchemasTest >> testReconstructionIsFreshAndNotResumable [
	<conforms: 'F-34.3-185'>
	| ex d r resumed |
	ex := ConformanceResumableFailure new messageText: 'r'; yourself.
	d := FailureDescription of: ex.
	r := d reconstruct.
	self deny: r == ex.
	self deny: r identityHash = ex identityHash.
	self assert: r signalContext isNil.
	self assert: r messageText equals: 'r'.
	self deny: r isResumable.
	"The original resumes; the reconstruction has no resumption authority."
	resumed := [ ex signal ] on: ConformanceResumableFailure do: [ :e | e resume: 7 ].
	self assert: resumed equals: 7.
	self should: [ [ r signal ] on: ConformanceResumableFailure do: [ :e | e resume: 7 ] ] raise: ProtectedSemanticsError.
	self deny: d reconstruct == r
]

{ #category : #fixtures }
ConformanceSchemasTest >> resuming: anException [
	"What a handler gets that resumes the signal of anException with 7: 7, or the name of the refusal."
	^ [ [ anException signal ] on: anException class do: [ :e | e resume: 7 ] ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #tests }
ConformanceSchemasTest >> testAReconstructionStaysOneAsLongAsItLives [
	"§19.11.8: however many others there are or have died, and wherever a collection has moved it. Its
	copy is a new exception and none (§28.2), and neither is one that the program has made."
	| description kept |
	description := FailureDescription of: (ConformanceResumableFailure new messageText: 'r'; yourself).
	kept := Array new: 100.
	1 to: 100 do: [ :i |
		10 timesRepeat: [ description reconstruct ].
		kept at: i put: description reconstruct ].
	1 to: 4 do: [ :round |
		kept do: [ :each |
			self deny: each isResumable.
			self assert: #ProtectedSemanticsError equals: (self resuming: each).
			self assert: each copy isResumable.
			self assert: 7 equals: (self resuming: each copy) ].
		round to: 100 by: 3 do: [ :i | kept at: i put: description reconstruct ].
		RuntimeDiagnostics collectGarbage ].
	self assert: 7 equals: (self resuming: ConformanceResumableFailure new)
]

{ #category : #tests }
ConformanceSchemasTest >> testADiscardedAttemptLeavesWhatIsKnownOfReconstructions [
	"§18.3, §19.11.8: neither what was known before the transaction, nor what is known of its own failure.
	A reconstruction that a transaction has made and kept is one after the commit too."
	| description before many failure made |
	description := FailureDescription of: (ConformanceResumableFailure new messageText: 'r'; yourself).
	before := description reconstruct.
	many := [ :last |
		| made |
		made := Array new: 200.
		1 to: 200 do: [ :i | made at: i put: description reconstruct ].
		self assert: #ProtectedSemanticsError equals: (self resuming: before).
		made do: [ :each | self assert: #ProtectedSemanticsError equals: (self resuming: each) ].
		last value: made ].
	failure := [ Transaction atomic: [ many value: [ :all | ConformanceResumableFailure new signal ] ] ]
		on: ConformanceResumableFailure
		do: [ :e | e return: e ].
	1 to: 2 do: [ :round |
		self assert: #TransactionBoundaryError equals: (self resuming: failure).
		self deny: failure isResumable.
		self assert: 7 equals: (self resuming: failure copy).
		self assert: #ProtectedSemanticsError equals: (self resuming: before).
		self assert: #ProtectedSemanticsError equals: (self resuming: description reconstruct).
		RuntimeDiagnostics collectGarbage ].
	made := Transaction atomic: [ many value: [ :all | all ] ].
	RuntimeDiagnostics collectGarbage.
	made do: [ :each | self assert: #ProtectedSemanticsError equals: (self resuming: each) ]
]

{ #category : #tests }
ConformanceSchemasTest >> testEstablishedSchemaIsImmutableAndSurvivesRebinding [
	<conforms: 'F-34.3-186'>
	| schema version d |
	"§34.3 'schema-changing edits being rejected or routed to a new class and descriptor'
	(§19.11.12; ADR-011 F.2 'Schema-changing edits'), the legs testable in M2: the established
	descriptor is frozen (instVarAt:put: → ImmutableError, isReadOnly), evaluating code leaves
	schema, tag and version untouched, and rebinding the class name leaves existing descriptions,
	their tag identity and the class's schema unchanged. The layout-change leg — a changed
	#escapeSchema rejected or routed to a new class and descriptor — is M7's code-modification
	protocol (§28.3)."
	schema := ExceptionEscapeSchema for: ConformanceTwinA.
	version := schema version.
	d := FailureDescription of: (ConformanceTwinA new messageText: 'before'; yourself).
	self assert: schema isReadOnly.
	self should: [ schema instVarAt: 2 put: #Other ] raise: ImmutableError.
	self should: [ schema instVarAt: 1 put: ConformanceTwinB ] raise: ImmutableError.
	self assert: schema tagName == #Twin.
	self assert: schema exceptionClass == ConformanceTwinA.
	Compiler evaluate: 'ConformanceTwinA new messageText: ''edit''; yourself'.
	self assert: (ExceptionEscapeSchema for: ConformanceTwinA) == schema.
	self assert: schema version equals: version.
	[ Smalltalk at: #ConformanceTwinA put: 3.
	  self assert: (Smalltalk at: #ConformanceTwinA) equals: 3.
	  self assert: d schema == schema.
	  self assert: d tag == #Twin.
	  self assert: (ExceptionEscapeSchema for: schema exceptionClass) == schema.
	  self assert: d reconstruct class == schema exceptionClass ]
		ensure: [ Smalltalk at: #ConformanceTwinA put: schema exceptionClass ].
	self assert: (Smalltalk at: #ConformanceTwinA) == schema exceptionClass.
	self assert: (ExceptionEscapeSchema for: ConformanceTwinA) == schema.
	self assert: schema version equals: version.
	self assert: (FailureDescription of: (ConformanceTwinA new messageText: 'after'; yourself)) schema == schema
]

{ #category : #tests }
ConformanceSchemasTest >> testALayoutChangeIsRoutedToANewClassAndDescriptor [
	<conforms: 'F-34.3-186'>
	| name defined |
	"§34.3 'schema-changing edits being rejected or routed to a new class and descriptor'
	(§19.11.12, §28.6.1, §28.6.2, §1.10), the layout-change leg ADR-011 F.2 appended to M7 (ADR-021
	C.4, C.5, I), through the one writer: a value class defined with PackageManager apply: of a
	ClassSave, a value of it, then the same header with a field added to #fields — a layout
	change, which the classifier calls descriptor-changing. Sent as an ordinary header change (a
	ClassUpdate) it is refused, naming #fields, and changes nothing; sent as a new version (a
	ClassSave with newVersion: true) it is routed to a new class with a fresh descriptor and
	nominal domain and the name is rebound to it, while the old value keeps its class, its
	descriptor, its domain and its hash. The class is removed through the manager afterwards;
	every run defines a fresh name. Skips, naming WS-C8.2, while the manager answers unavailable
	for class definitions."
	name := ('Conformance186Layout' , (Array new: 1) identityHash printString) asSymbol.
	defined := PackageManager
		apply: (self saveOf: name fields: #(#a #b) key: #(#a #b) newVersion: false)
		ifRefused: [ :answer | answer ].
	(defined isRefusal and: [ defined tag == #unavailable ]) ifTrue: [
		^ self skip: 'the layout-change leg runs over PackageManager''s class definition and new versions: needs WS-C8.2 (ADR-021 C.3-C.5)' ].
	[ | oldClass old descriptor domain hash refusal newClass fresh |
	  self deny: defined isRefusal.
	  oldClass := Smalltalk at: name.
	  old := oldClass fromFields: #(1 2).
	  descriptor := oldClass valueDescriptor.
	  domain := descriptor domain.
	  hash := old hash.
	  refusal := PackageManager
		apply: (ClassUpdate
			className: name
			definition: (self saveOf: name fields: #(#a #b #c) key: #(#a #b) newVersion: false) definition
			comment: nil)
		ifRefused: [ :answer | answer ].
	  self assert: refusal isRefusal.
	  self assert: #refused equals: refusal tag.
	  self assert: ((refusal properties ifNil: [ #() ]) includes: #fields).
	  self assert: (Smalltalk at: name) == oldClass.
	  self assert: oldClass valueDescriptor == descriptor.
	  PackageManager apply: (self saveOf: name fields: #(#a #b #c) key: #(#a #b) newVersion: true).
	  newClass := Smalltalk at: name.
	  self deny: newClass == oldClass.
	  self assert: name equals: newClass name.
	  self assert: #(#a #b #c) asArray equals: newClass valueDescriptor fieldNames asArray.
	  self deny: newClass valueDescriptor == descriptor.
	  self deny: newClass valueDescriptor domain == domain.
	  self assert: old class == oldClass.
	  self assert: oldClass valueDescriptor == descriptor.
	  self assert: descriptor domain == domain.
	  self assert: #(#a #b) asArray equals: descriptor fieldNames asArray.
	  self assert: hash equals: old hash.
	  self assert: old = (oldClass fromFields: #(1 2)).
	  fresh := newClass fromFields: #(1 2 nil).
	  self deny: fresh = old.
	  self deny: old = fresh ]
		ensure: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :answer | answer ] ]
]

{ #category : #fixtures }
ConformanceSchemasTest >> saveOf: aName fields: fieldNames key: keyNames newVersion: aBoolean [
	"F-34.3-186's change through the one writer (ADR-021 C.3, C.5): a value class of this package
	named aName, with the fields and the equality key given, as the Tonel header the browser sends."
	| list |
	list := [ :names | names inject: '' into: [ :text :each | text isEmpty ifTrue: [ '#' , each ] ifFalse: [ text , ', #' , each ] ] ].
	^ ClassSave
		package: #'Conformance-Schemas'
		definition: 'Class {
	#name : #' , aName , ',
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ ' , (list value: fieldNames) , ' ],
	#equalityKey : [ ' , (list value: keyNames) , ' ],
	#category : ''Conformance-Schemas''
}'
		comment: 'F-34.3-186''s layout-change leg (ConformanceSchemasTest)'
		newVersion: aBoolean
		methods: #()
]

{ #category : #tests }
ConformanceSchemasTest >> testRepeatedOutcomeObservationsExposeSafeRecords [
	<conforms: 'F-34.3-188'>
	| log future first second e1 e2 |
	"§34.3 'repeated outcome observations exposing safe records rather than producer exceptions'
	(§9.8.4, §19.11.10; ADR-011 F.3): awaitOutcome twice answers wrappers over the same safe
	description (equal records with the same tag identity, no Exception, the payload readable as
	data), while value twice delivers two fresh typed reconstructions of the declared class —
	never the producer's instance, whose identityHash the producer logged. A reconstruction is
	signalled in the observer (ADR-011 F.3 pushes the signal send), so its signal context, when it
	has one, is an activation of this process — the test's own send of value — and never the
	producer's signal activation (§19.11.8 'no continuation back to the original signal'); it is
	not resumable."
	log := SharedStorage size: 1 initial: nil.
	future := [ | ex | ex := ConformanceValidationFailure new setCode: 7. log at: 1 put: ex identityHash. ex signal ] future.
	first := future awaitOutcome.
	second := future awaitOutcome.
	self assert: first isFailed.
	self assert: second isFailed.
	self assert: first failureDescription = second failureDescription.
	self assert: first failureDescription schema == second failureDescription schema.
	self assert: first failureDescription tag == #ConformanceValidationFailure.
	self deny: (first failureDescription isKindOf: Exception).
	self assert: (first failureDescription fieldAt: #code ifAbsent: [ nil ]) equals: 7.
	e1 := [ future value. nil ] on: ConformanceValidationFailure do: [ :e | e return: e ].
	e2 := [ future value. nil ] on: ConformanceValidationFailure do: [ :e | e return: e ].
	self assert: e1 class == ConformanceValidationFailure.
	self assert: e2 class == ConformanceValidationFailure.
	self deny: e1 == e2.
	self assert: e1 code equals: 7.
	self deny: e1 identityHash = (log at: 1).
	self deny: e2 identityHash = (log at: 1).
	self deny: e1 signalContext == e2 signalContext.
	self assert: (e1 signalContext isNil or: [ e1 signalContext home receiver == self or: [ e1 signalContext receiver == future ] ]).
	self should: [ [ future value ] on: ConformanceValidationFailure do: [ :e | e resume: 1 ] ] raise: Error
]
