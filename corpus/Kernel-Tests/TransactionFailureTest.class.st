"Failure export at a transaction's abort boundary beyond the conformance rows (spec §18.2–18.3,
§19, §27.6.4; ADR-019 L.3–L.7; slice WS-X1.1 of ADR-019 R): resuming an exception reconstructed
at the boundary signals TransactionBoundaryError, and one reconstructed from a future's failure
ProtectedSemanticsError (L.5); a TransactionFailure's tag, messageText, reason and origin, and its
default action, which ends the process whatever the origin (L.6), a TransactionFailure crossing a
future's boundary as itself through its own
schema; values the attempt built copied out with their class, equality and hash, a value outside
its chunks kept, a value too large for a description delivered descriptively (L.3); a
projection of the attempt's identity graph whole after a collection; and, in the fault-injection
build, the reserved TransactionFailure delivered under encoding and reconstruction exhaustion
(L.7) over owned state — X-27.6.10-03's row tests write a shared cell as well — with the tag, the
origin and the packed minimal record, the next transaction reserving anew, and a descriptive
delivery's TransactionFailure that cannot be allocated delivering the reservation too, as does the failure
where a default action has returned, whose reservation no other transaction spends.
Slice WS-X1.2 adds a region-0 exception's own fields read in the attempt's view (L.3): what the
attempt stored there read from its redo buffer, a fresh object of a shared region making the
delivery descriptive and one from before the attempt surviving with its identity, the shared
fields showing their old values after the rollback; and a read of such a field that a commit
invalidated, scripted at #atomicAbortIntercepted, retrying the transaction instead of exporting.
The fixtures are TransactionSchemalessErrorFixture, TransactionSchemalessFailureFixture (a
schemaless non-Error whose default action ends the process: it crosses through its unwind before
WS-T1.3, as every exception but an unforwarded Warning or Notification afterwards),
TransactionValueFailureFixture and TransactionRegionZeroFailure (the boot process's instance, a
region-0 exception). Assertions run outside the transactions."
Class {
	#name : #TransactionFailureTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TransactionFailureTest >> report [
	"An identity graph to describe through a #projection field (ExportProjectionTest's)."
	^ ProjectionReportFixture
		source: 'x := 1 +'
		errors: (OrderedCollection new add: 'missing argument'; add: #expectedExpression; yourself)
		tree: (ProjectionNodeFixture chainOf: 3)
]

{ #category : #fixture }
TransactionFailureTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began, by any process: an
	arrival is recorded and never rolled back (ADR-019 P), so it counts what discarded attempts
	did too."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
TransactionFailureTest >> resumptionRefusalOf: anException [
	"The class of the exception that resuming anException in a handler signals, or #resumed."
	^ [ [ anException signal ] on: anException class do: [ :e | e resume: 7 ]. #resumed ]
		on: Error
		do: [ :e | e return: e class ]
]

{ #category : #fixture }
TransactionFailureTest >> failAt: pointSymbol operation: operationSymbol nth: anInteger during: aBlock [
	"Run aBlock with RuntimeFaultInjection's governor installed for the Reporting allocations of
	operationSymbol, skip without the fault-injection build, and assert that it fired."
	| fired |
	fired := RuntimeFaultInjection failAt: pointSymbol class: #reporting operation: operationSymbol nth: anInteger during: aBlock.
	fired == #notAvailable ifTrue: [ ^ self skip: 'needs feature fault-injection' ].
	self assert: fired == true
]

{ #category : #fixture }
TransactionFailureTest >> assertReserved: aFailure reason: aReason tag: aTag origin: anOrigin [
	"The reserved TransactionFailure delivered under exhaustion (L.7; §27.6.4): the reason, the tag
	(also its messageText), the origin, the packed minimal record and no description, so that no
	rejected reference is kept; resuming it signals TransactionBoundaryError."
	self assert: TransactionFailure equals: aFailure class.
	self assert: aReason equals: aFailure reason.
	self assert: aFailure isExhaustion.
	self assert: aTag equals: aFailure tag.
	self assert: aFailure tag == aFailure messageText.
	self assert: anOrigin equals: aFailure origin.
	self assert: aFailure description isNil.
	self assert: aFailure minimal isInteger.
	self assert: TransactionBoundaryError equals: ([ aFailure signal ] on: TransactionFailure do: [ :e | [ e resume: 7 ] on: TransactionBoundaryError do: [ :b | b return: b class ] ])
]

{ #category : #tests }
TransactionFailureTest >> testResumingAReconstructionReportsWhereItWasReconstructed [
	"L.5 (§18.3; F-34.3-185): Exception >> resume: asks the runtime before isResumable, which says only
	that the exception cannot be resumed and not why. An Error
	reconstructed at an abort boundary and a TransactionFailure signal TransactionBoundaryError
	when resumed; an Error reconstructed from a future's failure ProtectedSemanticsError; an Error
	that crossed nothing is refused as before, as not resumable."
	| crossed failure future |
	crossed := [ Transaction atomic: [ Error signal: 'crossed' ] ] on: Error do: [ :e | e return: e ].
	self assert: Error equals: crossed class.
	self assert: TransactionBoundaryError equals: (self resumptionRefusalOf: crossed).
	failure := [ Transaction atomic: [ TransactionSchemalessErrorFixture signal: 'described' ] ]
		on: TransactionFailure do: [ :e | e return: e ].
	self assert: TransactionBoundaryError equals: (self resumptionRefusalOf: failure).
	future := [ [ Error signal: 'in a future' ] future value ] on: Error do: [ :e | e return: e ].
	self assert: ProtectedSemanticsError equals: (self resumptionRefusalOf: future).
	self assert: Error equals: (self resumptionRefusalOf: (Error new messageText: 'plain'; yourself))
]

{ #category : #tests }
TransactionFailureTest >> testAReconstructionAnswersThatItIsNotResumable [
	"§5.5.5, §18.3: a handler that needs to know asks isResumable. The kernel's resumable exceptions
	answer true where they are signalled and false for a reconstruction, whether that was made at a
	transaction's boundary, at a closed child's or from a future's failure."
	{ Warning. Notification. ZeroDivide. MessageNotUnderstood } do: [ :type | | failing expect |
		failing := [
			[ type new signal: 'crossing' ] on: type do: [ :e |
				self assert: e isResumable.
				e pass ] ].
		expect := [ :refusal :operation | | crossed |
			crossed := operation on: type do: [ :e | e return: e ].
			self assert: type equals: crossed class.
			self deny: crossed isResumable.
			self assert: refusal equals: (self resumptionRefusalOf: crossed) ].
		expect value: TransactionBoundaryError value: [ Transaction atomic: failing ].
		Transaction atomic: [
			expect value: TransactionBoundaryError value: [ Transaction atomicNested: failing ] ].
		(type inheritsFrom: Error) ifTrue: [
			expect value: ProtectedSemanticsError value: [ [ type new signal: 'crossing' ] future value ] ] ]
]

{ #category : #tests }
TransactionFailureTest >> testAReconstructedMessageNotUnderstoodNamesItsSelector [
	"§19.11.6, §19.11.8 (slice WS-K39): MessageNotUnderstood's schema omits the message and the
	receiver, working objects, and declares the selector. Reconstructed at an abort boundary and
	from a future's failure, it has neither, and its messageText — computed from the description,
	which read the message's selector and so answered a MessageNotUnderstood of its own there —
	names the selector as the original's does; an instance never given a message names none."
	| crossed future |
	crossed := [ Transaction atomic: [ nil k39NotUnderstood: 3 ] ]
		on: MessageNotUnderstood do: [ :e | e return: e ].
	self assert: MessageNotUnderstood equals: crossed class.
	self assert: crossed message isNil.
	self assert: crossed receiver isNil.
	self assert: #k39NotUnderstood: equals: crossed selector.
	self assert: 'Message not understood: k39NotUnderstood:' equals: crossed messageText.
	future := [ [ nil k39NotUnderstood ] future value ]
		on: MessageNotUnderstood do: [ :e | e return: e ].
	self assert: MessageNotUnderstood equals: future class.
	self assert: future message isNil.
	self assert: 'Message not understood: k39NotUnderstood' equals: future messageText.
	self assert: 'Message not understood: k39NotUnderstood'
		equals: ([ nil k39NotUnderstood ] on: MessageNotUnderstood do: [ :e | e return: e messageText ]).
	self assert: 'Message not understood' equals: MessageNotUnderstood new messageText
]

{ #category : #tests }
TransactionFailureTest >> testADescriptiveFailureCarriesTheTagTheReasonAndTheOrigin [
	"L.6 (§19.8, §19.11.7, §33.3): an Error of a class without a schema of its own crosses as a
	TransactionFailure — no handler of its class receives it — tagged with the class name, which is
	also its messageText, with the reason #descriptive, the origin #error and the description the
	export produced, which carries the text and no payload."
	| var own failure |
	own := false.
	failure := [ [ Transaction atomic: [ TransactionSchemalessErrorFixture signal: 'schemaless' ] ]
			on: TransactionSchemalessErrorFixture do: [ :e | own := true. e return: nil ] ]
		on: TransactionFailure do: [ :e | e return: e ].
	self deny: own.
	self assert: TransactionFailure equals: failure class.
	self assert: failure isDescriptive.
	self assert: #TransactionSchemalessErrorFixture equals: failure tag.
	self assert: failure tag == failure messageText.
	self assert: #descriptive equals: failure reason.
	self assert: #error equals: failure origin.
	self deny: failure isExhaustion.
	self assert: failure minimal isNil.
	self assert: failure description isDescriptive.
	self assert: #TransactionSchemalessErrorFixture equals: failure description tag.
	self assert: 'schemaless' equals: failure description messageText.
	self assert: failure description fields isNil
]

{ #category : #tests }
TransactionFailureTest >> testANonErrorCrossesWithTheNonErrorOrigin [
	"L.6: the origin is a class test (§19.11.5: no method of the exception runs, isResumable
	included): a schemaless TestFailure subclass, which is no Error, crosses as a TransactionFailure
	whose origin is #nonError."
	| failure |
	failure := [ Transaction atomic: [ TransactionSchemalessFailureFixture new signal: 'not an error' ] ]
		on: TransactionFailure do: [ :e | e return: e ].
	self assert: TransactionFailure equals: failure class.
	self assert: #TransactionSchemalessFailureFixture equals: failure tag.
	self assert: #nonError equals: failure origin.
	self assert: #descriptive equals: failure reason
]

{ #category : #tests }
TransactionFailureTest >> testUnhandledItEndsTheProcessWhateverItsOrigin [
	"L.6, §18.2: unhandled, a TransactionFailure ends its process as an unhandled Error does — here a future's,
	whose failure then crosses the future's boundary as a TransactionFailure through its own typed schema, tag,
	reason and origin kept. So does one whose origin is #nonError, for which atomic: answered nil up to 0.10.0."
	| var failure |
	failure := [ [ Transaction atomic: [ TransactionSchemalessErrorFixture signal: 'in a future' ] ] future value. #survived ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	self assert: TransactionFailure equals: failure class.
	self assert: #TransactionSchemalessErrorFixture equals: failure tag.
	self assert: #descriptive equals: failure reason.
	self assert: #error equals: failure origin.
	self assert: failure description isDescriptive.
	failure := [ [ (Transaction atomic: [ TransactionSchemalessFailureFixture new signal: 'not an error'. #fellThrough ]) -> #continued ] future value ]
		on: TransactionFailure
		do: [ :e | e return: e ].
	self assert: TransactionFailure equals: failure class.
	self assert: #TransactionSchemalessFailureFixture equals: failure tag.
	self assert: #nonError equals: failure origin
]

{ #category : #tests }
TransactionFailureTest >> testValuesOfTheAttemptAreCopiedOut [
	"L.3 (§19.3, §1.1): a value the aborted attempt built is copied out of its chunks — the payload
	of the typed reconstruction is an equal value of the same class with the same hash, and a
	collection leaves it whole —, however deep it is (§1.4); a value from before the attempt is the
	very object; a value of more nodes than a payload may have cannot be encoded faithfully, so the
	delivery is descriptive with the field omitted (§19.8), never silently cut."
	| before var caught failure chain |
	before := 3 -> 4.
	caught := [ Transaction atomic: [ (TransactionValueFailureFixture new setPayload: 1 -> (2 -> 'two'); yourself) signal ] ]
		on: TransactionValueFailureFixture do: [ :e | e return: e payload ].
	RuntimeDiagnostics collectGarbage.
	self assert: Association equals: caught class.
	self assert: 1 -> (2 -> 'two') equals: caught.
	self assert: (1 -> (2 -> 'two')) hash equals: caught hash.
	self assert: 'two' equals: caught value value.
	caught := [ Transaction atomic: [ (TransactionValueFailureFixture new setPayload: before; yourself) signal ] ]
		on: TransactionValueFailureFixture do: [ :e | e return: e payload ].
	self assert: caught == before.
	"An array literal the attempt converted: the copy is the value a literal written here is (§1.11)."
	caught := [ Transaction atomic: [ (TransactionValueFailureFixture new setPayload: { 1. 'two'. { 3 raisedTo: 90 } asLiteralArray } asLiteralArray; yourself) signal ] ]
		on: TransactionValueFailureFixture do: [ :e | e return: e payload ].
	self assert: caught == { 1. 'two'. { 3 raisedTo: 90 } asLiteralArray } asLiteralArray.
	self assert: (caught class == LiteralArray and: [ RuntimeDiagnostics isReferenceFree: caught ]).
	chain := [ :levels | (1 to: levels) inject: 0 into: [ :deep :each | each -> deep ] ].
	caught := [ Transaction atomic: [ (TransactionValueFailureFixture new setPayload: (chain value: 1000); yourself) signal ] ]
		on: TransactionValueFailureFixture do: [ :e | e return: e payload ].
	self assert: (chain value: 1000) == caught.
	failure := [ Transaction atomic: [ (TransactionValueFailureFixture new setPayload: (chain value: 33000); yourself) signal ] ]
		on: TransactionFailure do: [ :e | e return: e ].
	self assert: #TransactionValueFailureFixture equals: failure tag.
	self assert: #descriptive equals: failure reason.
	self assert: failure description isOmitted.
	self assert: failure description isTruncated.
	self assert: #absent equals: (failure description fieldAt: #payload ifAbsent: [ #absent ])
]

{ #category : #tests }
TransactionFailureTest >> testAProjectionOfTheAttemptsGraphSurvivesACollection [
	"L.3 with ADR-016 §3: a #projection field whose identity graph the aborted attempt built is
	described by fresh ProjectedDescriptions allocated outside the attempt's chunks, its texts
	copied out; a collection after the abort leaves the description whole, while the graph
	itself stayed behind (§19.5)."
	| report errors tree |
	report := [ Transaction atomic: [ (ProjectionFailureFixture report: self report) signal: 'parse failed' ] ]
		on: ProjectionFailureFixture do: [ :e | e return: e report ].
	RuntimeDiagnostics collectGarbage.
	self assert: ProjectedDescription equals: report class.
	self assert: #ProjectionReportFixture equals: report className.
	self assert: 'x := 1 +' equals: (report fieldAt: #source).
	errors := report fieldAt: #errors.
	self assert: 2 equals: (errors fieldAt: #size).
	self assert: #('missing argument' #expectedExpression) asArray equals: (errors fieldAt: #elements).
	tree := report fieldAt: #tree.
	self assert: 'n1' equals: (tree fieldAt: #label).
	self assert: 'n2' equals: (((tree fieldAt: #children) fieldAt: #elements) first fieldAt: #label)
]

{ #category : #tests }
TransactionFailureTest >> testReferencesReadOutOfASharedFieldAreValidatedInTheAttemptsView [
	"L.3 (§19.4-19.5, §19.2; WS-X1.2): the fields of a region-0 exception are shared locations,
	which the attempt that signals it writes into its redo buffer and which the export reads from
	there. A fresh object of a shared region, allocated by the attempt and stored into the
	#survivingReference field, would point into the discarded chunks: the delivery is a
	descriptive TransactionFailure carrying the tag, marked as omitting, without the field
	(F-34.3-180's shape), and the attempt's own note reported. An object of the region from before
	the attempt, stored there instead, crosses as a surviving reference that keeps its identity —
	its contents those the rollback restored, not a snapshot (§19.4) — and the shared fields show
	the values they had before the attempt."
	| shared region before |
	TransactionRegionZeroFailure reset.
	shared := TransactionRegionZeroFailure shared.
	region := SharedRegion create.
	before := region allocateDuring: [ Array with: #entry ].
	[ | failure caught |
		failure := [ Transaction atomic: [
				shared setNote: 'fresh' reference: (region allocateDuring: [ Array with: #inside ]).
				shared signal: 'fresh' ] ]
			on: TransactionFailure
			do: [ :e | e return: e ].
		self assert: TransactionFailure equals: failure class.
		self assert: #TransactionRegionZeroFailure equals: failure tag.
		self assert: #descriptive equals: failure reason.
		self assert: failure description isOmitted.
		self assert: #absent equals: (failure description fieldAt: #reference ifAbsent: [ #absent ]).
		self assert: 'fresh' equals: (failure description fieldAt: #note ifAbsent: [ #absent ]).
		RuntimeDiagnostics collectGarbage.
		self assert: failure description isOmitted.
		self assert: #absent equals: (failure description fieldAt: #reference ifAbsent: [ #absent ]).
		self assert: shared reference isNil.
		self assert: shared note isNil.
		caught := [ Transaction atomic: [
				before at: 1 put: #tentative.
				shared setNote: 'before' reference: before.
				shared signal: 'kept' ] ]
			on: TransactionRegionZeroFailure
			do: [ :e | e return: e ].
		self assert: TransactionRegionZeroFailure equals: caught class.
		self deny: caught == shared.
		self assert: caught reference == before.
		self assert: 'before' equals: caught note.
		self assert: 'kept' equals: caught messageText.
		self assert: #entry equals: (before at: 1).
		self assert: shared reference isNil.
		self assert: shared note isNil.
		self assert: shared storedMessageText isNil ]
		ensure: [ TransactionRegionZeroFailure reset ]
]

{ #category : #tests }
TransactionFailureTest >> testAConflictOnTheExceptionsOwnSharedFieldRetriesInsteadOfExporting [
	"L.3, D.3, B.6 (§19.2: 'internal conflict retries do not export application failure
	descriptions'; WS-X1.2): a transaction reads the note of the region-0 exception and signals it
	with a text built from it; the script holds it at #atomicAbortIntercepted, before the export,
	while this process commits a new note. Released, the export reads the note past the attempt's
	read version, the extension finds the attempt's own read of it changed, and the attempt
	retries: the first attempt exports nothing — the handler outside runs once — and the second
	delivers its own view, the new note and the text it built from it, read from its redo buffer."
	| script var delivered |
	TransactionRegionZeroFailure reset.
	TransactionRegionZeroFailure shared setNote: 'first' reference: nil.
	script := ScheduleScript named: #sharedFieldRetries.
	script checkpoint: #atomicAbortIntercepted for: 'signaller' occurrence: 1.
	script checkpoint: #noteCommitted.
	script order: #noteCommitted before: #atomicAbortIntercepted.
	[ self runSchedule: script during: [ | holder |
			holder := [
				Processor activeProcess name: 'signaller'.
				[ Transaction atomic: [ | shared |
						shared := TransactionRegionZeroFailure shared.
						Checkpoint reach: #signalling.
						shared signal: 'about ' , shared note ] ]
					on: TransactionRegionZeroFailure
					do: [ :e |
						Checkpoint reach: #delivered.
						e return: e messageText -> e note ] ] future.
			Checkpoint await: #atomicAbortIntercepted.
			Transaction atomic: [ TransactionRegionZeroFailure shared setNote: 'second' reference: nil ].
			Checkpoint reach: #noteCommitted.
			delivered := holder value ].
		self assert: 'about second' -> 'second' equals: delivered.
		self assert: 2 equals: (self arrivalsAt: #signalling).
		self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
		self assert: 1 equals: (self arrivalsAt: #delivered).
		self assert: 'second' equals: TransactionRegionZeroFailure shared note.
		self assert: TransactionRegionZeroFailure shared storedMessageText isNil ]
		ensure: [ TransactionRegionZeroFailure reset ]
]

{ #category : #tests }
TransactionFailureTest >> testEncodingExhaustionDeliversTheReservedFailure [
	"L.7 (§27.6.4, §27.6.10 row 3), the encoding leg over owned state: the first Reporting
	allocation of the export fails; the rollback completes regardless and the handler outside
	receives the reserved TransactionFailure — #encodingExhaustion, the Error's tag and origin, the
	packed minimal record —; the next transaction reserves anew and commits. Needs the
	fault-injection build."
	| owned var failure |
	owned := Array with: #entry.
	failure := nil.
	self failAt: #duringFailureEncoding operation: #failureEncode nth: 1 during: [
		failure := [ Transaction atomic: [ owned at: 1 put: #tentative. Error signal: 'exhausted' ] ]
			on: TransactionFailure do: [ :e | e return: e ] ].
	self assertReserved: failure reason: #encodingExhaustion tag: #Error origin: #error.
	self assert: #entry equals: (owned at: 1).
	self assert: #committed equals: (Transaction atomic: [ owned at: 1 put: #later. #committed ]).
	self assert: #later equals: (owned at: 1)
]

{ #category : #tests }
TransactionFailureTest >> testReconstructionExhaustionDeliversTheReservedFailure [
	"L.7, the reconstruction leg over owned state: the typed reconstruction's fault hook fires after
	the rollback, and the reserved TransactionFailure arrives with #reconstructionExhaustion; with
	the hook's second arrival failing instead, a schemaless Error's descriptive TransactionFailure
	cannot be allocated, and the reserved one arrives with its tag. Needs the fault-injection
	build."
	| owned var failure |
	owned := Array with: #entry.
	failure := nil.
	self failAt: #duringFailureEncoding operation: #failureReconstruct nth: 1 during: [
		failure := [ Transaction atomic: [ owned at: 1 put: #tentative. Error signal: 'exhausted' ] ]
			on: TransactionFailure do: [ :e | e return: e ] ].
	self assertReserved: failure reason: #reconstructionExhaustion tag: #Error origin: #error.
	self assert: #entry equals: (owned at: 1).
	self failAt: #duringFailureEncoding operation: #failureReconstruct nth: 2 during: [
		failure := [ Transaction atomic: [ owned at: 1 put: #tentative. TransactionSchemalessErrorFixture signal: 'exhausted' ] ]
			on: TransactionFailure do: [ :e | e return: e ] ].
	self assertReserved: failure reason: #reconstructionExhaustion tag: #TransactionSchemalessErrorFixture origin: #error.
	self assert: #entry equals: (owned at: 1).
	self assert: #committed equals: (Transaction atomic: [ #committed ])
]

{ #category : #tests }
TransactionFailureTest >> testANonErrorUnderExhaustionEndsTheProcessUnhandled [
	"L.6–L.7, §18.2: under exhaustion the reserved TransactionFailure keeps the origin the export armed it
	with, a schemaless non-Error's is #nonError, and unhandled it ends a future's process. Needs the
	fault-injection build."
	| var outcome |
	outcome := nil.
	self failAt: #duringFailureEncoding operation: #failureEncode nth: 1 during: [
		outcome := [ (Transaction atomic: [ TransactionSchemalessFailureFixture new signal: 'not an error'. #fellThrough ]) -> #continued ] future awaitOutcome ].
	self assert: #TransactionFailure equals: outcome failureDescription className
]

{ #category : #tests }
TransactionFailureTest >> testALostValueUnderExhaustionDeliversTheReservedFailure [
	"§18.2, §27.6.4; L.7: the Warning crosses typed, nobody takes it and its default action returns. The failure
	that atomic: signals then cannot be allocated: the reservation of the process arrives, with the Warning as
	its cause, and the next transaction reserves anew. Needs the fault-injection build."
	| var failure |
	failure := nil.
	self failAt: #duringFailureEncoding operation: #failureReconstruct nth: 2 during: [
		failure := [ Transaction atomic: [ [ Notification signal: 'lost' ] on: Notification do: [ :e | e pass ] ] ]
			on: TransactionFailure do: [ :e | e return: e ] ].
	self assertReserved: failure reason: #reconstructionExhaustion tag: #Notification origin: #nonError.
	self assert: 'lost' equals: failure cause messageText.
	self assert: #committed equals: (Transaction atomic: [ #committed ])
]

{ #category : #tests }
TransactionFailureTest >> testTheReservationIsThatOfTheCrossing [
	"§18.2, §27.6.4; L.7: the exception has crossed, and before its default action returns another transaction of the
	process is lost in a shortage, by that action or by a handler that passes the exception. It spends a reservation of
	its own. Memory is still short as the action returns, and the first transaction has its reservation. Needs the
	fault-injection build."
	(TransactionShortageFixture short: [ ]) == #notAvailable ifTrue: [ ^ self skip: 'needs feature fault-injection' ].
	#('action' 'handler') do: [ :who | | state failure |
		state := SharedStorage size: 3 initial: nil.
		failure := [ [ Transaction atomic: [ (TransactionShortageFixture state: state text: who) signal ] ]
			on: TransactionShortageFixture
			do: [ :e |
				who = 'handler' ifTrue: [ e exhaust ].
				e pass ] ]
					on: TransactionFailure
					do: [ :e | e return: e ].
		self assert: #(true true) asArray equals: { state at: 2. TransactionShortageFixture end: state }.
		self assertReserved: failure reason: #reconstructionExhaustion tag: #TransactionShortageFixture origin: #nonError.
		self assert: who equals: failure cause messageText ].
	self assert: #committed equals: (Transaction atomic: [ #committed ])
]

{ #category : #tests }
TransactionFailureTest >> testTheReservedFailureItselfIsLost [
	"§18.2, §27.6.4, §27.6.5; L.7: in a shortage the reservation of the transaction is what crosses. The program has
	changed TransactionFailure so that its default action returns (§28.3), which it does not of itself, and memory is
	short then too. No other reservation is left. Nobody has taken this one, so it is signalled once more, at the
	transaction's expression, and can be handled. In the second case a handler outside hands the exception on from inside
	the transaction. Needs the fault-injection build."
	(TransactionShortageFixture short: [ ]) == #notAvailable ifTrue: [ ^ self skip: 'needs feature fault-injection' ].
	TransactionFailure
		addSelector: #defaultAction
		withMethod: (Compiler compile: 'defaultAction ^ #late' in: TransactionFailure classified: #testing).
	[ {
		{ [ Transaction atomic: [ Error signal: 'lost' ] ]. #Error. #error }.
		{ [ [ Warning signal: 'lost' ] on: Warning do: [ :w | Transaction atomic: [ w pass ] ] ]. #Warning. #nonError } } do: [ :case |
			| first second seen last |
			first := SharedStorage size: 3 initial: nil.
			second := SharedStorage size: 3 initial: nil.
			seen := OrderedCollection new.
			TransactionShortageFixture begin: first.
			last := (case at: 1) on: TransactionFailure do: [ :e |
				seen add: e.
				seen size = 1 ifTrue: [
					self assert: (TransactionShortageFixture end: first).
					TransactionShortageFixture begin: second.
					e pass ].
				e return: e ].
			self assert: (TransactionShortageFixture end: second).
			self assert: 2 equals: seen size.
			self assertReserved: last reason: #reconstructionExhaustion tag: (case at: 2) origin: (case at: 3).
			self assert: last cause isNil ] ]
		ensure: [ TransactionFailure removeSelector: #defaultAction ].
	self assert: #committed equals: (Transaction atomic: [ #committed ])
]

{ #category : #fixture }
TransactionFailureTest class >> failureMadeTyped: aBoolean [
	"A TransactionFailure with a tag and an origin that no table knows, all made where this is sent. It crosses typed,
	or as a description, since an OrderedCollection does not cross."
	| symbol failure |
	symbol := [ :text | | bytes |
		bytes := Symbol basicNew: text size.
		text asByteArray doWithIndex: [ :byte :index | bytes basicAt: index put: byte ].
		bytes complete ].
	failure := TransactionFailure basicNew.
	failure
		instVarNamed: 'tag' put: (symbol value: 'aTagOfItsOwn');
		instVarNamed: 'origin' put: (symbol value: 'anOrigin').
	aBoolean ifFalse: [ failure instVarNamed: 'description' put: OrderedCollection new ].
	^ failure
]

{ #category : #tests }
TransactionFailureTest >> testATagAndAnOriginThatAProgramMadeCross [
	"L.6, §1.1, §19.11.5: a program makes a TransactionFailure with a tag and an origin of its own. What leaves the
	transaction, typed or not, and the process has the interned Symbols, which outlive both."
	#(true false) do: [ :typed |
		{ [ Transaction atomic: [ (TransactionFailureTest failureMadeTyped: typed) signal ] ].
		[ Transaction atomic: [ Transaction atomicNested: [ (TransactionFailureTest failureMadeTyped: typed) signal ] ] ].
		[ [ Transaction atomic: [ (TransactionFailureTest failureMadeTyped: typed) signal ] ] future value ] }
			doWithIndex: [ :leaving :index | | failure |
				failure := leaving on: TransactionFailure do: [ :e | e return: e ].
				RuntimeDiagnostics collectGarbage.
				self
					assert: { typed. index. #aTagOfItsOwn. #anOrigin }
					equals: { typed. index. failure tag. failure origin } ] ]
]

{ #category : #tests }
TransactionFailureTest >> testATagThatIsNoCompletedSymbolDoesNotCross [
	"L.6: with an unfinished Symbol as the tag or the origin, the failure that crosses is told as any other
	exception is, by its class."
	#(true false) do: [ :typed |
		#('tag' 'origin') do: [ :slot | | failure |
			failure := [ Transaction atomic: [ | made |
				made := TransactionFailureTest failureMadeTyped: typed.
				made instVarNamed: slot put: (Symbol basicNew: 3).
				made signal ] ] on: TransactionFailure do: [ :e | e return: e ].
			RuntimeDiagnostics collectGarbage.
			self
				assert: { typed. slot. #TransactionFailure. #error }
				equals: { typed. slot. failure tag. failure origin } ] ]
]
