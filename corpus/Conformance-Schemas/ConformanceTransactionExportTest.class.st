"The escape-schema rows of stage 5 (spec §19.3–19.11, §18.2 steps 4–7; ADR-019 L.3–L.8, Q.1):
failure export across a transaction's abort boundary. A value payload keeps its non-key fields
(F-34.3-055); a value equal by key to an admissible one but embedding an identity of the aborted
attempt is delivered descriptively (F-34.3-056); reconstruction runs no constructor, accessor or
printer of the exception and copies a value payload out without its constructor (F-34.3-057); an
embedded discarded identity makes the export a safe descriptive failure that holds no reference
into the discarded attempt (F-34.3-180); a surviving reference is validated against the boundary
it crosses (F-34.3-181); and establishing a schema inside a transaction is refused before effect
(F-34.3-187). The fixtures are this package's; ConformanceCountingValue counts its constructor's
calls through checkpoint arrivals, which no rollback removes. Written by WS-D5's round 1; the
tests run since WS-X1.1 (export and reconstruction over WS-T1.1's boundary), F-34.3-187's since
WS-T1.3's effect gate. F-34.3-181's child-abort leg is M6's (ADR-019 L.8, ADR-020 R.3): an
allocation of the parent attempt surviving an atomicNested: layer's abort with its identity, and
one of the layer refused, which WS-D6 wrote in M6's round 1 and which runs since WS-X2.1 (the
layer's recipient, its own label; the layer's failure in the enclosing layer's chunks) merged after
WS-T3.1 (the layers). F-34.3-187's declaration-route leg is M7's (ADR-021 I; slice WS-D7.2 over
WS-A11.1's classDefine): an exception class declared at run time with Behavior primDefine: has its
escape schema validated completely before the class exists — seven invalid schemas refused with
InvalidDeclaration, no class bound, Error's subclasses and the code-modification epoch unchanged —,
its declaration is refused inside a transaction with TransactionEffectError, and its established
schema is immutable afterwards and governs the export of its failures across an abort boundary."
Class {
	#name : #ConformanceTransactionExportTest,
	#superclass : #TestCase,
	#category : 'Conformance-Schemas'
}

{ #category : #faults }
ConformanceTransactionExportTest class >> faultOf: aBlock [
	"Evaluate aBlock and answer #ok, or the class name of the Error it signalled as a Symbol."
	^ [ aBlock value. #ok ]
		on: Error
		do: [ :e | e return: e class name asSymbol ]
]

{ #category : #notes }
ConformanceTransactionExportTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #tests }
ConformanceTransactionExportTest >> testAValuePayloadKeepsItsNonKeyFieldsAcrossAnAbort [
	<conforms: 'F-34.3-055'>
	| caught |
	"§34.3 'failure export preserving non-key representation fields' (§19.3: the encoding
	'describes the complete representation, not merely the equality key'; ADR-019 L.3): inside
	Transaction atomic: a ConformanceValueCarrier carrying a ConformanceNoteValue built in the
	attempt — key 1, non-key note 'x' — is signalled and crosses. The value, allocated in the
	attempt, is copied out: the reconstruction's payload has the class ConformanceNoteValue, the
	key 1 and the note 'x', and is = to a value built outside with the same key."
	caught := [ Transaction atomic: [
			(ConformanceValueCarrier new setNote: (ConformanceNoteValue key: 1 note: 'x'); yourself) signal ] ]
		on: ConformanceValueCarrier
		do: [ :e | e return: e note ].
	self assert: ConformanceNoteValue equals: caught class.
	self assert: 1 equals: caught key.
	self assert: 'x' equals: caught note.
	self assert: (ConformanceNoteValue key: 1 note: 'x') equals: caught.
	self assert: (ConformanceNoteValue key: 1 note: 'x') hash equals: caught hash
]

{ #category : #tests }
ConformanceTransactionExportTest >> testAValueEmbeddingADiscardedIdentityIsDeliveredDescriptively [
	<conforms: 'F-34.3-056'>
	| var typed failure |
	"§34.3 'failure export rejecting an embedded discarded identity despite valid value equality'
	(§19.3: 'an identity reference to a discarded allocation remains forbidden even when embedded
	in an immutable value or used only as an equality-key component'; ADR-019 L.3, L.6): the
	attempt builds a ConformanceNoteValue whose key is 1 and whose non-key note is an Array
	allocated in the attempt — a value equal, by its key, to an admissible one — and signals a
	ConformanceValueCarrier carrying it. The Array is discarded with the attempt, so the export
	cannot be typed: the outside handler receives a descriptive TransactionFailure tagged with the
	carrier's class and marked as omitting, which holds no reference to the payload; no
	ConformanceValueCarrier handler runs."
	typed := false.
	failure := [ [ Transaction atomic: [
				(ConformanceValueCarrier new
					setNote: (ConformanceNoteValue key: 1 note: (Array with: #discarded));
					yourself) signal ] ]
			on: ConformanceValueCarrier
			do: [ :e | typed := true. e return: nil ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	self deny: typed.
	self assert: (failure isKindOf: TransactionFailure).
	self assert: failure isDescriptive.
	self assert: #ConformanceValueCarrier equals: failure tag.
	self assert: #descriptive equals: failure reason.
	self assert: failure description isOmitted.
	self assert: #absent equals: (failure description fieldAt: #note ifAbsent: [ #absent ]).
	self assert: (ConformanceNoteValue key: 1 note: 'admissible') = (ConformanceNoteValue key: 1 note: #anyOther)
]

{ #category : #tests }
ConformanceTransactionExportTest >> testReconstructionRunsNoConstructorAccessorOrPrinter [
	<conforms: 'F-34.3-057'>
	| counting creations initializations var caught noisy carried |
	"§34.3 'reconstruction invoking no application constructor or serializer' (§19.3, §19.11.5,
	§19.11.8; ADR-019 L.4): exceptions created before the transaction and signalled inside it
	cross and are reconstructed after the rollback without running new or initialize —
	ConformanceCountingFailure's counters keep the values the creation left —, nor an accessor,
	the printer, = or hash — ConformanceNoisyFailure's counter stays 0. A value payload built
	inside the attempt with ConformanceCountingValue's counting constructor is copied out without
	calling it again: the constructor ran once (one arrival at its checkpoint, which no rollback
	removes), and the copy has its class and its count."
	ConformanceCountingFailure resetLog.
	counting := ConformanceCountingFailure new.
	creations := ConformanceCountingFailure creations.
	initializations := ConformanceCountingFailure initializations.
	caught := [ Transaction atomic: [ counting signal: 'counted' ] ]
		on: ConformanceCountingFailure
		do: [ :e | e return: e ].
	self assert: ConformanceCountingFailure equals: caught class.
	self deny: caught == counting.
	self assert: 'counted' equals: caught messageText.
	self assert: creations equals: ConformanceCountingFailure creations.
	self assert: initializations equals: ConformanceCountingFailure initializations.
	noisy := ConformanceNoisyFailure new setPayload: 'stored'; yourself.
	ConformanceNoisyFailure resetLog.
	caught := [ Transaction atomic: [ noisy signal ] ]
		on: ConformanceNoisyFailure
		do: [ :e | e return: e ].
	self assert: 0 equals: ConformanceNoisyFailure touches.
	self deny: caught == noisy.
	self assert: ConformanceNoisyFailure equals: caught class.
	carried := [ Transaction atomic: [
			(ConformanceValueCarrier new setNote: (ConformanceCountingValue count: 7); yourself) signal ] ]
		on: ConformanceValueCarrier
		do: [ :e | e return: e note ].
	self assert: ConformanceCountingValue equals: carried class.
	self assert: 7 equals: carried count.
	self assert: 1 equals: (self arrivalsAt: ConformanceCountingValue constructedCheckpoint)
]

{ #category : #tests }
ConformanceTransactionExportTest >> testAnEmbeddedDiscardedIdentityMakesTheExportDescriptive [
	<conforms: 'F-34.3-180'>
	| failure description |
	"§34.3 'embedded discarded identities causing safe export failure' (§19.5, §19.11.6; ADR-019
	L.3, L.6, L.8): a ConformancePayloadFailure whose completed-value payload embeds an Array
	allocated in the attempt (1 -> anArray) crosses the boundary. The field cannot be encoded
	faithfully, so the delivery is a descriptive TransactionFailure carrying the tag and marked as
	omitting, holding no reference into the discarded attempt: the payload field is absent from
	its description, and after a collection the failure and its description are unchanged (the
	runtime itself asserts in debug builds that the collection cleared no reference into
	discarded chunks, ADR-019 B.7)."
	failure := [ Transaction atomic: [
			(ConformancePayloadFailure new
				setPayload: 1 -> (Array with: #discarded) reference: nil items: #();
				yourself) signal ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	self assert: failure isDescriptive.
	self assert: #ConformancePayloadFailure equals: failure tag.
	description := failure description.
	self assert: description isOmitted.
	self assert: #absent equals: (description fieldAt: #payload ifAbsent: [ #absent ]).
	RuntimeDiagnostics collectGarbage.
	self assert: description == failure description.
	self assert: #ConformancePayloadFailure equals: failure tag.
	self assert: description isOmitted
]

{ #category : #tests }
ConformanceTransactionExportTest >> testASurvivingReferenceIsValidatedAgainstTheReceivingBoundary [
	<conforms: 'F-34.3-181'>
	| pre caught failure fromFuture |
	"§34.3 'surviving references being validated relative to each receiving boundary' (§19.4,
	§19.11.10; ADR-019 L.3): an Array allocated before the transaction and written inside it is a
	ConformancePayloadFailure's #survivingReference payload; at the abort boundary it survives —
	the reconstruction refers to the same object, whose contents the rollback restored (§19.4:
	'The preserved reference is not a snapshot of prior contents'). An Array allocated inside the
	attempt, in the same field, is rejected: the delivery is a descriptive TransactionFailure. A
	future's own Array in that field is not admissible at the future's result boundary either,
	where the receiving domain does not own it: delivered descriptively. The child-abort leg —
	an allocation of the parent attempt surviving a child's abort — is M6's (L.8)."
	pre := Array with: #entry.
	caught := [ Transaction atomic: [
			pre at: 1 put: #tentative.
			(ConformancePayloadFailure new setPayload: nil reference: pre items: #(); yourself) signal ] ]
		on: ConformancePayloadFailure
		do: [ :e | e return: e ].
	self assert: ConformancePayloadFailure equals: caught class.
	self assert: caught reference == pre.
	self assert: #entry equals: (pre at: 1).
	failure := [ Transaction atomic: [
			(ConformancePayloadFailure new setPayload: nil reference: (Array with: #inside) items: #(); yourself) signal ] ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	self assert: failure isDescriptive.
	self assert: #ConformancePayloadFailure equals: failure tag.
	fromFuture := [ [
			| own |
			own := Array with: #future.
			(ConformancePayloadFailure new setPayload: nil reference: own items: #(); yourself) signal ] future value.
		nil ]
			on: IndependentFailure
			do: [ :e | e return: e ].
	self assert: fromFuture isDescriptive
]

{ #category : #tests }
ConformanceTransactionExportTest >> testOnlyAnArrayIsABoundedSequence [
	"§19.11.4: a #boundedSequence is an array literal or a read-only Array. An Interval, a Point, an
	Association and a Fraction hold references in their fields, and so do read-only objects of the
	runtime, here the descriptor of a transfer unit and a FailureDescription, but none is a sequence:
	the kind is violated, and the failure arrives as a description that lacks the field and says so
	(§19.11.6). No export takes such an object apart into an Array of its slots. The same holds at a
	transaction's abort boundary, at a future's result and in FailureDescription of:."
	| sequences others |
	sequences := { #(1 #two). { 1. #two } asReadOnlyCopy. #() }.
	others := {
		1 to: 5 by: 2. 3 @ 4. #key -> 7. 1 / 2.
		TransferUnit define: OwnedRegion create.
		FailureDescription of: (Error new messageText: 'inner'; yourself).
		'text' }.
	(self exportsOf: sequences) with: sequences do: [ :exports :given |
		exports do: [ :description |
			self assert: description isTyped.
			self deny: description isOmitted.
			self assert: (description fieldAt: #items ifAbsent: [ #absent ]) equals: given asArray.
			self assert: (description fieldAt: #items ifAbsent: [ #absent ]) isReadOnly ] ].
	(self exportsOf: others) with: others do: [ :exports :given |
		exports do: [ :description |
			self assert: description isDescriptive description: given printString.
			self assert: description tag == #ConformancePayloadFailure description: given printString.
			self assert: description isOmitted description: given printString.
			self
				assert: (description fieldAt: #items ifAbsent: [ #absent ]) == #absent
				description: given printString ] ]
]

{ #category : #notes }
ConformanceTransactionExportTest >> exportsOf: items [
	"For each of items, as the #boundedSequence of a failure, the descriptions of that failure: at an
	abort boundary, at a future's result, and in the process itself. A failure that arrives typed is
	described again."
	| described |
	described := [ :aBlock |
		aBlock
			on: ConformancePayloadFailure, TransactionFailure, IndependentFailure
			do: [ :e | e return: ((e isKindOf: ConformancePayloadFailure)
				ifTrue: [ FailureDescription of: e ]
				ifFalse: [ e description ]) ] ].
	^ items collect: [ :item |
		{ described value: [ Transaction atomic: [
			(ConformancePayloadFailure new setPayload: nil reference: nil items: item; yourself) signal ] ].
		described value: [ [
			(ConformancePayloadFailure new setPayload: nil reference: nil items: item; yourself) signal ] future value ].
		FailureDescription of: (ConformancePayloadFailure new setPayload: nil reference: nil items: item; yourself) } ]
]

{ #category : #tests }
ConformanceTransactionExportTest >> testAParentAllocationSurvivesALayersAbort [
	<conforms: 'F-34.3-181'>
	| outcome |
	"§34.3 'surviving references being validated relative to each receiving boundary', the
	child-abort leg (§19.4: a surviving reference keeps its identity, 'not a snapshot of prior
	contents'; §19.5, §19.9, §20.14; ADR-020 F.2, G.4, R.3): inside Transaction atomic: an Array
	the outer attempt allocated before an atomicNested: layer, written by the layer, is a
	ConformancePayloadFailure's #survivingReference payload. Across the layer's abort it survives
	with its identity — the reconstruction the enclosing attempt receives refers to the same
	object, its contents back at the layer's entry —, since the enclosing attempt owns it; an Array
	the layer allocated, in the same field, is refused, discarded with the layer: the enclosing
	attempt's handler receives a descriptive TransactionFailure. The transaction commits."
	outcome := Transaction atomic: [
		| parentArray typed descriptive |
		parentArray := Array with: #parent.
		typed := [ Transaction atomicNested: [
				parentArray at: 1 put: #layer.
				(ConformancePayloadFailure new setPayload: nil reference: parentArray items: #(); yourself) signal ] ]
			on: ConformancePayloadFailure
			do: [ :e | e return: { e reference == parentArray. parentArray at: 1 } ].
		descriptive := [ Transaction atomicNested: [
				(ConformancePayloadFailure new setPayload: nil reference: (Array with: #layer) items: #(); yourself) signal ] ]
			on: TransactionFailure, ConformancePayloadFailure
			do: [ :e | e return: { (e isKindOf: TransactionFailure) and: [ e isDescriptive ]. e class name } ].
		{ typed at: 1. typed at: 2. descriptive at: 1. descriptive at: 2 } ].
	self assert: { true. #parent. true. #TransactionFailure } equals: outcome
]

{ #category : #tests }
ConformanceTransactionExportTest >> testSchemaEstablishmentIsRefusedInsideATransaction [
	<conforms: 'F-34.3-187'>
	| epoch classes schema refusals |
	"§34.3 'transaction-forbidden schema establishment being rejected before effect' (§19.11.12:
	'Schema establishment and schema-changing code operations are forbidden inside
	transactions'; §28.3; ADR-019 H.2, L.8): inside Transaction atomic: establishing a value
	class with ValueClass named:fields:equalityKey:, the same with an export projection, and the
	same declaration through Compiler evaluate: each signal TransactionEffectError before any
	effect, and the transaction, which handles them, commits. Afterwards no class of that name is
	bound, ValueObject has the subclasses and the code-modification epoch the value it had, and
	the escape schema of an established exception class is the same descriptor."
	epoch := RuntimeDiagnostics codeModificationEpoch.
	classes := ValueObject subclasses size.
	schema := ExceptionEscapeSchema for: ConformanceTwinA.
	refusals := Transaction atomic: [
		{ ConformanceTransactionExportTest faultOf: [
				ValueClass named: #ConformanceRefused187 fields: #(#a #b) equalityKey: #(#a) ].
		  ConformanceTransactionExportTest faultOf: [
				ValueClass
					named: #ConformanceRefused187
					fields: #(#a #b)
					equalityKey: #(#a)
					constraints: nil
					exportProjection: { #fields -> { #a -> #immutableText } } ].
		  ConformanceTransactionExportTest faultOf: [
				Compiler evaluate: 'ValueClass named: #ConformanceRefused187 fields: #(#a) equalityKey: #(#a)' ] } ].
	self
		assert: { #TransactionEffectError. #TransactionEffectError. #TransactionEffectError }
		equals: refusals.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self assert: classes equals: ValueObject subclasses size.
	self assert: #absent equals: (Smalltalk at: #ConformanceRefused187 ifAbsent: [ #absent ]).
	self assert: schema == (ExceptionEscapeSchema for: ConformanceTwinA)
]

{ #category : #tests }
ConformanceTransactionExportTest >> testARunTimeDeclaredSchemaIsValidatedBeforeTheClassExists [
	<conforms: 'F-34.3-187'>
	| name epoch subclasses refusals inside class schema version failure caught |
	"§34.3 'transaction-forbidden schema establishment being rejected before effect' (§19.11.1,
	§19.11.12, §28.3; ADR-021 I, C.3; ADR-019 H.2), the declaration route M7 opened (WS-A11.1's
	classDefine, Behavior primDefine:) for an exception class with its #escapeSchema: the schema
	is validated completely before the class exists — a field that is no instance variable, an
	instance variable it does not account for, a kind that is no representation kind, a
	runtime-handled field as payload, a field both declared and omitted, an unknown key, a schema
	on a class that is no Exception: each InvalidDeclaration before any effect, no class bound
	under the name, Error's subclasses as they were, the code-modification epoch unchanged —; the
	declaration inside Transaction atomic: is refused before effect with TransactionEffectError;
	outside, the schema is established with the class, immutable afterwards (instVarAt:put: is
	ImmutableError, and primUpdate: refuses #escapeSchema, the descriptor and its version
	unchanged), and it governs the export: a failure of the class crosses a transaction's abort
	boundary typed, reconstructed as the class with its field. Every run declares a fresh name."
	name := ('Conformance187Failure' , (Array new: 1) identityHash printString) asSymbol.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	subclasses := Error subclasses size.
	refusals := {
		self failureNamed: name superclass: #Error instVars: #(#code) schema: {
			#tag -> #Conformance187. #delivery -> #typed.
			#fields -> { #messageText -> #immutableText. #code -> #scalar. #missing -> #scalar } }.
		self failureNamed: name superclass: #Error instVars: #(#code #extra) schema: (self schema187).
		self failureNamed: name superclass: #Error instVars: #(#code) schema: {
			#tag -> #Conformance187. #delivery -> #typed.
			#fields -> { #messageText -> #immutableText. #code -> #notARepresentationKind } }.
		self failureNamed: name superclass: #Error instVars: #(#code) schema: {
			#tag -> #Conformance187. #delivery -> #typed.
			#fields -> { #messageText -> #immutableText. #code -> #scalar. #signalContext -> #scalar } }.
		self failureNamed: name superclass: #Error instVars: #(#code) schema: {
			#tag -> #Conformance187. #delivery -> #typed.
			#fields -> { #messageText -> #immutableText. #code -> #scalar }. #omitting -> { #code -> nil } }.
		self failureNamed: name superclass: #Error instVars: #(#code) schema: (self schema187) , { #unknownKey -> 1 }.
		self failureNamed: name superclass: #IdentityObject instVars: #(#messageText #code) schema: (self schema187) }
			collect: [ :definition | ConformanceTransactionExportTest faultOf: [ Behavior primDefine: definition ] ].
	self
		assert: #(#InvalidDeclaration #InvalidDeclaration #InvalidDeclaration #InvalidDeclaration #InvalidDeclaration #InvalidDeclaration #InvalidDeclaration) asArray
		equals: refusals.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self assert: subclasses equals: Error subclasses size.
	self deny: (Smalltalk includesKey: name).
	inside := Transaction atomic: [
		ConformanceTransactionExportTest faultOf: [
			Behavior primDefine: (self failureNamed: name superclass: #Error instVars: #(#code) schema: self schema187) ] ].
	self assert: #TransactionEffectError equals: inside.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self deny: (Smalltalk includesKey: name).
	class := Behavior primDefine: (self failureNamed: name superclass: #Error instVars: #(#code) schema: self schema187).
	self assert: epoch < RuntimeDiagnostics codeModificationEpoch.
	schema := ExceptionEscapeSchema for: class.
	self assert: schema exceptionClass == class.
	self assert: #Conformance187 == schema tagName.
	self assert: schema isTyped.
	self assert: schema isReadOnly.
	version := schema version.
	self should: [ schema instVarAt: 2 put: #Other ] raise: ImmutableError.
	self should: [ class primUpdate: { #escapeSchema -> { #tag -> #Other } } ] raise: InvalidDeclaration.
	self assert: schema == (ExceptionEscapeSchema for: class).
	self assert: version equals: schema version.
	self assert: #Conformance187 == schema tagName.
	failure := class new.
	failure instVarAt: 5 put: 42.
	caught := [ Transaction atomic: [ failure signal: 'declared at run time' ] ]
		on: class
		do: [ :e | e return: e ].
	self assert: class equals: caught class.
	self deny: caught == failure.
	self assert: 42 equals: (caught instVarAt: 5).
	self assert: 'declared at run time' equals: caught messageText.
	self assert: schema == (ExceptionEscapeSchema for: class)
]

{ #category : #fixtures }
ConformanceTransactionExportTest >> failureNamed: aSymbol superclass: aSuperclassName instVars: anArray schema: schemaPairs [
	"F-34.3-187's run-time declaration (Behavior primDefine:, ADR-021 C.3): an exception class
	named aSymbol with the instance variables anArray after Error's and the escape schema
	schemaPairs, a ClassDefinition as classDefine reads it."
	^ {
		#name -> aSymbol.
		#superclass -> aSuperclassName.
		#instVars -> anArray.
		#category -> #'Conformance-Schemas'.
		#escapeSchema -> schemaPairs }
]

{ #category : #fixtures }
ConformanceTransactionExportTest >> schema187 [
	"A valid schema for F-34.3-187's class: its message text and its code, typed."
	^ {
		#tag -> #Conformance187.
		#delivery -> #typed.
		#fields -> { #messageText -> #immutableText. #code -> #scalar } }
]
