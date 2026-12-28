"Tests of ADR-016 §3, declarative export projections (the ADR-004 and ADR-011 F amendments). A
class declares #exportProjection as header data; the image builder validates it completely and
establishes an immutable ExportProjection whose identity is the projection's tag, and the kernel
collections and streams have built-in ones. A failure field declared #projection (or #described,
which encodes the same while describers do not exist) crosses as a fresh ProjectedDescription
value produced by the trusted encoder with raw slot reads: typed reconstruction installs it in
the field, descriptive delivery lists it. The fixtures are a parse-report-like identity graph
(ProjectionReportFixture with a tree of ProjectionNodeFixtures that point back at their
parents), a subclass without a projection, a class without one, a projection with small limits
and one whose methods count their invocations.

The tests cover the descriptor, typed and descriptive delivery through a future, inheritance,
undeclared fields and classes without a projection, explicit truncation by bytes, sequence
length, depth and nodes, cycles and the absence of aliasing, a shared value described once, the
absence of any message to the described object (as F-34.3-175 for schemas) or of any constructor at reconstruction (as
F-34.3-176), descriptions crossing further boundaries as values, and the minimal failure on
exhaustion in the fault-injection build. Slice WS-X1.2 (ADR-019 L.3) adds projections of shared
storage — a region-0 object (the fixture ProjectionRegionZeroFixture) and an object of a shared
region — read in the view of the execution that fails: the attempt's own tentative write at its
abort boundary and in a FailureDescription of: it runs, the committed value outside any
transaction while another transaction holds a tentative one; and a projection read that a commit
invalidated, scripted at #atomicAbortIntercepted, retrying the transaction, whose first attempt
exports nothing and whose second delivers its own view. Runs under both executors and in the
parallel soak."
Class {
	#name : #ExportProjectionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ExportProjectionTest >> describe: anObject [
	"The ProjectedDescription the trusted encoder produces for anObject in a #projection field."
	^ (FailureDescription of: (ProjectionFailureFixture report: anObject)) fieldAt: #report ifAbsent: [ nil ]
]

{ #category : #fixture }
ExportProjectionTest >> report [
	^ ProjectionReportFixture
		source: 'x := 1 +'
		errors: (OrderedCollection new add: 'missing argument'; add: #expectedExpression; yourself)
		tree: (ProjectionNodeFixture chainOf: 3)
]

{ #category : #fixture }
ExportProjectionTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began, by any process: an
	arrival is recorded and never rolled back (ADR-019 P), so it counts what discarded attempts
	did too."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
ExportProjectionTest >> sourcesProjecting: aReport [
	"ADR-019 L.3 (WS-X1.2): the source a projection of aReport — a ProjectionReportFixture whose
	slots are shared locations — reports at each export point, and the source committed after
	each: at the abort boundary of a transaction that wrote it (1) and after that abort (2); in a
	FailureDescription of: run by a transaction that wrote it and commits (3); outside any
	transaction, while another transaction holds a tentative write of it at a checkpoint (4), and
	after that one commits (5)."
	| aborted afterAbort inside script var holder var outside |
	aborted := [ Transaction atomic: [
			aReport setSource: 'aborted' errors: nil tree: nil.
			(ProjectionFailureFixture report: aReport) signal: 'aborting' ] ]
		on: ProjectionFailureFixture
		do: [ :e | e return: (e report fieldAt: #source) ].
	afterAbort := aReport source.
	inside := Transaction atomic: [
		aReport setSource: 'inside' errors: nil tree: nil.
		(self describe: aReport) fieldAt: #source ].
	script := ScheduleScript named: #projectionOutside.
	script checkpoint: #tentativelyWritten for: 'writer'.
	script checkpoint: #describedOutside.
	script order: #describedOutside before: #tentativelyWritten.
	self runSchedule: script during: [
		holder := [
			Processor activeProcess name: 'writer'.
			Transaction atomic: [
				aReport setSource: 'later' errors: nil tree: nil.
				Checkpoint reach: #tentativelyWritten.
				#committed ] ] future.
		Checkpoint await: #tentativelyWritten.
		outside := (self describe: aReport) fieldAt: #source.
		Checkpoint reach: #describedOutside.
		self assert: #committed equals: holder value ].
	^ { aborted. afterAbort. inside. outside. aReport source }
]

{ #category : #fixture }
ExportProjectionTest >> projectionRetryOver: aReport [
	"ADR-019 L.3, D.3 (§19.2; WS-X1.2): a transaction reads aReport's source and signals a failure
	that projects aReport; the script holds it at #atomicAbortIntercepted — the exception
	crossing, before the export — while this process commits a new source. Released, the
	export's projection reads the source past the attempt's read version, the extension finds the
	attempt's own earlier read of it changed, and the attempt retries instead of exporting; the
	second attempt reads the new source and its export delivers. Answers what the handler outside
	received: the message text -> the projected source."
	| script var delivered |
	script := ScheduleScript named: #projectionRetries.
	script checkpoint: #atomicAbortIntercepted for: 'projector' occurrence: 1.
	script checkpoint: #sourceCommitted.
	script order: #sourceCommitted before: #atomicAbortIntercepted.
	self runSchedule: script during: [ | holder |
		holder := [
			Processor activeProcess name: 'projector'.
			[ Transaction atomic: [
					Checkpoint reach: #projecting.
					(ProjectionFailureFixture report: aReport) signal: aReport source ] ]
				on: ProjectionFailureFixture
				do: [ :e |
					Checkpoint reach: #delivered.
					e return: e messageText -> (e report fieldAt: #source) ] ] future.
		Checkpoint await: #atomicAbortIntercepted.
		Transaction atomic: [ aReport setSource: 'concurrent' errors: nil tree: nil ].
		Checkpoint reach: #sourceCommitted.
		delivered := holder value ].
	^ delivered
]

{ #category : #tests }
ExportProjectionTest >> testEstablishedProjectionsAreDescriptors [
	| projection |
	projection := ExportProjection for: ProjectionReportFixture.
	self assert: projection notNil.
	self assert: projection projectedClass == ProjectionReportFixture.
	self assert: projection fieldNames equals: #(#source #errors #tree) asArray.
	self assert: (projection fields collect: [ :pair | pair at: 2 ]) equals: #(#immutableText #projection #projection) asArray.
	self assert: projection limits equals: { #depth -> 32. #nodes -> 20000. #bytes -> 1048576 }.
	self assert: projection version equals: 1.
	self assert: projection tagIdentity == projection.
	self deny: projection isKernel.
	self assert: (ExportProjection for: ProjectionReportFixture) == projection.
	self should: [ projection instVarAt: 3 put: #() ] raise: ImmutableError.
	"The slot is the class's own: a subclass that declares none has none, and its instances are
	described through the superclass's."
	self assert: (ExportProjection for: ProjectionSpecialReportFixture) isNil.
	self assert: (ExportProjection describing: ProjectionSpecialReportFixture) == projection.
	self assert: (ExportProjection for: ProjectionOpaqueFixture) isNil.
	self assert: (ExportProjection describing: ProjectionOpaqueFixture) isNil.
	self assert: (ExportProjection for: Object) isNil
]

{ #category : #tests }
ExportProjectionTest >> testRunTimeValueClassEstablishesItsProjection [
	"A run-time definition establishes a projection exactly as the boot does for a header,
	validated completely first: a value that embeds a process-owned collection is not admissible
	as a value and is described through it."
	| class projection value d |
	class := ValueClass named: #ProjectionRunTimeValue fields: #(label items) equalityKey: #(label) constraints: nil
		exportProjection: { #fields -> { #label -> #immutableText. #items -> #projection }. #limits -> { #depth -> 4 } }.
	projection := ExportProjection for: class.
	self assert: projection projectedClass == class.
	self assert: projection fieldNames equals: #(#label #items) asArray.
	self assert: projection limits equals: { #depth -> 4 }.
	self assert: projection tagIdentity == projection.
	value := class fromFields: { 'run time'. OrderedCollection new add: 1; yourself }.
	d := self describe: value.
	self assert: d className == #ProjectionRunTimeValue.
	self assert: d projection == projection.
	self assert: (d fieldAt: #label) equals: 'run time'.
	self assert: ((d fieldAt: #items) fieldAt: #elements) equals: #(1) asArray.
	"A projection that is not complete and sound creates nothing."
	self should: [ ValueClass named: #ProjectionRunTimeRefused fields: #(a) equalityKey: #(a) constraints: nil
		exportProjection: { #fields -> { #b -> #projection } } ] raise: InvalidDeclaration.
	self should: [ ValueClass named: #ProjectionRunTimeRefused fields: #(a) equalityKey: #(a) constraints: nil
		exportProjection: { #fields -> { #a -> #printString } } ] raise: InvalidDeclaration.
	self should: [ ValueClass named: #ProjectionRunTimeRefused fields: #(a) equalityKey: #(a) constraints: nil
		exportProjection: { #fields -> #(). #limits -> { #depth -> 0 } } ] raise: InvalidDeclaration.
	self should: [ ValueClass named: #ProjectionRunTimeRefused fields: #(a) equalityKey: #(a) constraints: nil
		exportProjection: { #fields -> #(). #tag -> #T } ] raise: InvalidDeclaration
]

{ #category : #tests }
ExportProjectionTest >> testKernelProjectionsAreBuiltIn [
	"ADR-016's first open question, decided with the slice: the kernel collections and streams
	have built-in projections whose kernel names the extraction; Interval is a reference-free
	value and needs none."
	| expected |
	expected := { #Array -> #indexed. #OrderedCollection -> #ordered. #Set -> #set. #IdentitySet -> #set.
		#Dictionary -> #dictionary. #IdentityDictionary -> #dictionary. #StringBuilder -> #text.
		#ByteBuffer -> #bytes. #ReadStream -> #stream. #WriteStream -> #stream. #ReadWriteStream -> #stream }.
	expected do: [ :pair |
		| projection |
		projection := ExportProjection for: (Smalltalk at: pair key).
		self assert: projection isKernel.
		self assert: projection kernel == pair value.
		self assert: projection fields isEmpty ].
	self assert: (ExportProjection for: Interval) isNil.
	self assert: (ExportProjection for: CollectStream) isNil.
	self assert: (RuntimeDiagnostics isReferenceFree: (1 to: 10))
]

{ #category : #tests }
ExportProjectionTest >> testParseReportGraphCrossesTyped [
	"A child's failure carries the report through #projection: value delivers the typed
	reconstruction with the description installed in the field (§19.11.8), awaitOutcome the same
	description as data (§19.11.10)."
	| f report errors tree child |
	f := [ (ProjectionFailureFixture report: (ProjectionReportFixture
			source: 'x := 1 +'
			errors: (OrderedCollection new add: 'missing argument'; add: #expectedExpression; yourself)
			tree: (ProjectionNodeFixture chainOf: 3))) signal: 'parse failed' ] future.
	report := [ f value. nil ] on: ProjectionFailureFixture do: [ :e | e report ].
	self assert: report class == ProjectedDescription.
	self assert: report className == #ProjectionReportFixture.
	self assert: report projection == (ExportProjection for: ProjectionReportFixture).
	self assert: report fieldNames equals: #(#source #errors #tree) asArray.
	self assert: report marks isEmpty.
	self assert: (report fieldAt: #source) equals: 'x := 1 +'.
	errors := report fieldAt: #errors.
	self assert: errors className == #OrderedCollection.
	self assert: errors projection == (ExportProjection for: OrderedCollection).
	self assert: (errors fieldAt: #size) equals: 2.
	self assert: (errors fieldAt: #elements) equals: #('missing argument' #expectedExpression) asArray.
	tree := report fieldAt: #tree.
	self assert: (tree fieldAt: #label) equals: 'n1'.
	self assert: (tree fieldAt: #parent) isNil.
	child := ((tree fieldAt: #children) fieldAt: #elements) first.
	self assert: (child fieldAt: #label) equals: 'n2'.
	"The back-reference to the parent is cut: a reference to an object on the current path."
	self assert: (child fieldAt: #parent) isCycle.
	self assert: (child fieldAt: #parent) className == #ProjectionNodeFixture.
	self assert: (child fieldAt: #parent) fieldNames isEmpty.
	self assert: ((f awaitOutcome payload fieldAt: #report ifAbsent: [ nil ]) fieldAt: #source) equals: 'x := 1 +'
]

{ #category : #tests }
ExportProjectionTest >> testDescribedFieldIsListedByDescriptiveDelivery [
	"#described encodes as #projection while describers do not exist (ADR-016 §4); a descriptive
	failure arrives as IndependentFailure whose description lists the ProjectedDescription."
	| f d report |
	f := [ (ProjectionDescribedFailureFixture report: (ProjectionReportFixture source: 'src' errors: nil tree: nil)) signal: 'described' ] future.
	d := [ f value. nil ] on: IndependentFailure do: [ :e | e description ].
	self assert: d isDescriptive.
	self assert: d tag == #ProjectionDescribedFailureFixture.
	report := d fieldAt: #report ifAbsent: [ nil ].
	self assert: report className == #ProjectionReportFixture.
	self assert: (report fieldAt: #source) equals: 'src'.
	self assert: (report fieldAt: #errors) isNil.
	self assert: ((f awaitOutcome payload fieldAt: #report ifAbsent: [ nil ]) fieldAt: #source) equals: 'src'
]

{ #category : #tests }
ExportProjectionTest >> testInheritedProjectionReadsNoSubclassField [
	| special d |
	special := ProjectionSpecialReportFixture source: 'special' errors: nil tree: nil.
	special secret: [ :x | x ].
	d := self describe: special.
	self assert: d isInherited.
	self assert: d className == #ProjectionSpecialReportFixture.
	self assert: d projection == (ExportProjection for: ProjectionReportFixture).
	self assert: d fieldNames equals: #(#source #errors #tree) asArray.
	self assert: (d fieldAt: #secret ifAbsent: [ #absent ]) == #absent.
	self assert: (d fieldAt: #source) equals: 'special'
]

{ #category : #tests }
ExportProjectionTest >> testUndeclaredFieldsAndClassesWithoutProjection [
	"A field the projection does not name is never read; an object whose class chain declares no
	projection is described by its class name only."
	| report d opaque |
	report := ProjectionReportFixture source: 'src' errors: (ProjectionOpaqueFixture holding: OrderedCollection new) tree: nil.
	report scratch: [ :x | x ].
	d := self describe: report.
	self assert: (d fieldAt: #scratch ifAbsent: [ #absent ]) == #absent.
	opaque := d fieldAt: #errors.
	self assert: opaque hasNoProjection.
	self assert: opaque marks equals: #(#noProjection) asArray.
	self assert: opaque className == #ProjectionOpaqueFixture.
	self assert: opaque fieldNames isEmpty.
	self assert: opaque projection isNil.
	"A description that lists no fields holds no identity reference."
	self assert: (RuntimeDiagnostics isReferenceFree: opaque)
]

{ #category : #tests }
ExportProjectionTest >> testTruncationIsExplicit [
	"ProjectionBoundedFixture declares #depth 2, #bytes 11 and #sequenceLength 3."
	| inner outer d items nested |
	inner := ProjectionBoundedFixture text: nil items: nil next: (ProjectionBoundedFixture text: nil items: nil next: nil).
	outer := ProjectionBoundedFixture text: 'abcdefghij' items: (OrderedCollection new add: 1; add: 2; add: 3; add: 4; add: 5; yourself) next: inner.
	d := self describe: outer.
	"#bytes: the three elements take a byte each (§1.4), the text is cut to the eight left, and the
	description says so."
	self assert: (d fieldAt: #text) equals: 'abcdefgh'.
	self assert: d isTruncated.
	self assert: d truncationReason == #bytes.
	"#sequenceLength: the first three elements and the whole size."
	items := d fieldAt: #items.
	self assert: (items fieldAt: #size) equals: 5.
	self assert: (items fieldAt: #elements) equals: #(1 2 3) asArray.
	self assert: items truncationReason == #sequenceLength.
	"#depth: the fixture's object is level 1 and its next level 2; level 3 is its class name."
	nested := d fieldAt: #next.
	self deny: nested isTruncated.
	self assert: (nested fieldAt: #next) isTruncated.
	self assert: (nested fieldAt: #next) truncationReason == #depth.
	self assert: (nested fieldAt: #next) fieldNames isEmpty.
	self assert: (nested fieldAt: #next) className == #ProjectionBoundedFixture
]

{ #category : #tests }
ExportProjectionTest >> testOnlyAnArrayIsABoundedSequence [
	"§19.11.4: an array literal or a read-only Array crosses as a fresh read-only Array. Any other
	object is not of the kind and is described as an undeclared one is: a value as itself, a
	read-only object of the runtime by its class name, never as an Array of its slots."
	| exported unit |
	exported := [ :given | (self describe: (ProjectionSequenceFixture items: given)) fieldAt: #items ].
	{ #(1 #two). { 1. #two } asReadOnlyCopy } do: [ :sequence |
		self assert: (exported value: sequence) equals: { 1. #two }.
		self assert: (exported value: sequence) isReadOnly ].
	{ 1 to: 5 by: 2. 3 @ 4. #key -> 7 } do: [ :value |
		self assert: (exported value: value) class == value class description: value printString.
		self assert: (exported value: value) equals: value ].
	unit := exported value: (TransferUnit define: OwnedRegion create).
	self assert: unit className == #TransferUnit.
	self assert: unit hasNoProjection.
	self assert: unit fieldNames isEmpty
]

{ #category : #tests }
ExportProjectionTest >> testOnlyAnArrayHoldsTheElementsOfACollection [
	"ADR-016: a kernel layout that the encoder does not recognise lists no fields. Reflection can put
	any object where a collection has its array; an Interval there is no storage of elements, and its
	fields are not described as such."
	| ordered set dictionary |
	ordered := OrderedCollection withAll: #(1 2 3).
	set := Set withAll: #(1 2 3).
	dictionary := Dictionary new.
	dictionary at: 1 put: 2.
	self assert: ((self describe: ordered) fieldAt: #elements) equals: { 1. 2. 3 }.
	self assert: ((self describe: set) fieldAt: #size) equals: 3.
	self assert: ((self describe: dictionary) fieldAt: #size) equals: 1.
	ordered instVarNamed: 'firstIndex' put: 1.
	ordered instVarNamed: 'lastIndex' put: 3.
	{ ordered. set. dictionary } do: [ :collection | | described |
		collection instVarNamed: 'array' put: (1 to: 5 by: 2).
		described := self describe: collection.
		self assert: described className == collection class name.
		self assert: described fieldNames isEmpty ].
	ordered instVarNamed: 'array' put: #(4 5 6).
	self assert: ((self describe: ordered) fieldAt: #elements) equals: { 4. 5. 6 }
]

{ #category : #tests }
ExportProjectionTest >> testABoundedSequenceFieldTakesAnArrayAlone [
	"A projection's #boundedSequence field lists a read-only Array element by element; any other
	object is described by the projection's own rule, as itself where it may cross and otherwise
	explicitly — never as an Array of its slots (an Interval's first, last and step)."
	| class items |
	class := ValueClass named: #ProjectionSequenceValue fields: #(held items) equalityKey: #(items) constraints: nil
		exportProjection: { #fields -> { #items -> #boundedSequence } }.
	items := [ :anObject | (self describe: (class fromFields: { OrderedCollection new. anObject })) fieldAt: #items ].
	self assert: (items value: #(1 2 3)) equals: { 1. 2. 3 }.
	{ 1 to: 5 by: 2. 3 @ 4. 1 / 2. #key -> 7 } do: [ :each |
		self assert: (items value: each) class == each class description: each printString.
		self assert: (items value: each) equals: each ].
	self assert: (items value: (Array with: 5 with: 6)) className == #Array.
	self assert: (items value: #key -> (OrderedCollection with: 4)) className == #Association.
	self assert: (items value: #key -> (OrderedCollection with: 4)) hasNoProjection
]

{ #category : #tests }
ExportProjectionTest >> testNodeBudgetTruncates [
	"ProjectionNodeBudgetFixture declares #nodes 6, counting every description and every encoded
	value: the fixture (1), its items field (2), the collection's description (3) and three
	elements (4 to 6); the fourth element no longer fits, and the collection says so."
	| d items |
	d := self describe: (ProjectionNodeBudgetFixture items: ((1 to: 10) inject: OrderedCollection new into: [ :all :each | all add: each; yourself ])).
	self deny: d isTruncated.
	items := d fieldAt: #items.
	self assert: (items fieldAt: #size) equals: 10.
	self assert: (items fieldAt: #elements) equals: #(1 2 3) asArray.
	self assert: items isTruncated.
	self assert: items truncationReason == #nodes
]

{ #category : #tests }
ExportProjectionTest >> testASharedValueIsDescribedOnce [
	"A value of 24 levels, each of which holds the one below twice, does not cross as itself: at its
	bottom is a collection. A value has no identity, so both occurrences share one description and it
	counts once (§1.4); for each path there would be 16 million, far beyond the payload's nodes."
	| class var value var d |
	class := ValueClass named: #ProjectionSharingValue fields: #(left right) equalityKey: #(left right) constraints: nil
		exportProjection: { #fields -> { #left -> #projection. #right -> #projection } }.
	value := OrderedCollection new add: 1; yourself.
	24 timesRepeat: [ value := class fromFields: { value. value } ].
	d := self describe: value.
	23 timesRepeat: [
		self deny: d isTruncated.
		self assert: (d fieldAt: #left) == (d fieldAt: #right).
		d := d fieldAt: #right ].
	d := d fieldAt: #right.
	self assert: (d fieldAt: #elements) equals: #(1) asArray
]

{ #category : #tests }
ExportProjectionTest >> testSharedSubobjectsAreDescribedAgain [
	"No aliasing crosses (§19.5): a node reachable twice is described at each occurrence, and
	neither occurrence is a cycle — only a reference back to the current path is."
	| shared root d first second |
	shared := ProjectionNodeFixture label: 'shared'.
	root := ProjectionNodeFixture label: 'root'.
	root children add: shared; add: shared.
	d := self describe: root.
	first := ((d fieldAt: #children) fieldAt: #elements) first.
	second := ((d fieldAt: #children) fieldAt: #elements) last.
	self assert: (first fieldAt: #label) equals: 'shared'.
	self assert: (second fieldAt: #label) equals: 'shared'.
	self deny: first isCycle.
	self deny: second isCycle.
	self deny: (first fieldAt: #children) fieldValues == (second fieldAt: #children) fieldValues
]

{ #category : #tests }
ExportProjectionTest >> testEncoderSendsNoMessageToTheDescribedObject [
	"As F-34.3-175 for schemas: the projected fields are read by position, so no accessor,
	printer, = or hash of the described objects runs; reconstruction runs no constructor (as
	F-34.3-176)."
	| noisy d r |
	noisy := ProjectionNoisyFixture payload: (ProjectionNoisyFixture payload: 'inner').
	ProjectionNoisyFixture resetLog.
	d := self describe: noisy.
	self assert: ProjectionNoisyFixture touches equals: 0.
	self assert: ((d fieldAt: #payload) fieldAt: #payload) equals: 'inner'.
	r := (FailureDescription of: (ProjectionFailureFixture report: noisy)) reconstruct.
	self assert: r class == ProjectionFailureFixture.
	self assert: r report className == #ProjectionNoisyFixture.
	self assert: ProjectionNoisyFixture touches equals: 0.
	noisy payload.
	self assert: ProjectionNoisyFixture touches equals: 1
]

{ #category : #tests }
ExportProjectionTest >> testDescriptionsAreValuesThatCrossAgain [
	"A ProjectedDescription is a fresh read-only value: it crosses a shared cell and a future as
	data, and a description of a description is the value itself."
	| d cell again |
	d := self describe: self report.
	self should: [ d instVarAt: 2 put: #other ] raise: ImmutableError.
	self assert: d equals: d.
	cell := SharedStorage size: 1 initial: nil.
	cell at: 1 put: d.
	self assert: (cell at: 1) == d.
	self assert: [ ((cell at: 1) fieldAt: #source) size ] future value equals: 8.
	again := self describe: d.
	self assert: again == d
]

{ #category : #tests }
ExportProjectionTest >> testExhaustionEndsInTheMinimalFailure [
	"A Reporting allocation failing in the middle of a projection ends the whole export in the
	minimal failure (§27.6.4): a SmallInteger record, no partial description. Needs the
	fault-injection build."
	| var result fired |
	result := nil.
	fired := RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 4 during: [
		result := FailureDescription of: (ProjectionFailureFixture report: self report) ].
	fired == #notAvailable ifTrue: [ ^ self skip: 'needs feature fault-injection' ].
	self assert: fired == true.
	self assert: result isInteger.
	self assert: (FailureDescription of: (ProjectionFailureFixture report: self report)) isTyped
]

{ #category : #tests }
ExportProjectionTest >> testAProjectionOfARegionZeroObjectReadsInTheExportersView [
	"ADR-019 L.3 (§19.2, §19.11.5; ADR-016 §3 as amended; WS-X1.2): the slots of a region-0
	object are shared locations, and a projection reads them in the view of the execution that
	fails. At a transaction's abort boundary the description reports the attempt's own tentative
	write, read from its redo buffer before the rollback, which then discards it; a
	FailureDescription of: inside a transaction reports its own write too; outside any transaction
	a projection reads the committed value, never another transaction's tentative one."
	ProjectionRegionZeroFixture reset.
	[ self
		assert: #('aborted' 'committed' 'inside' 'inside' 'later') asArray
		equals: (self sourcesProjecting: ProjectionRegionZeroFixture report) ]
		ensure: [ ProjectionRegionZeroFixture reset ]
]

{ #category : #tests }
ExportProjectionTest >> testAnAssociationThatIsLentIsUnreadableInItsDictionary [
	"§4.4, §19.11.5: the authority over a dictionary is none over an Association that lies in another region. While
	that is lent, a description of the dictionary tells nothing of it but its class (and told the key and what
	the borrower had just written). The rest of the dictionary is described as before."
	| region dictionary table association borrowed |
	region := OwnedRegion create.
	dictionary := Dictionary new.
	dictionary at: #key put: 'the owner''s'.
	association := region allocateDuring: [ Association basicNew ].
	association instVarAt: 1 put: #key; instVarAt: 2 put: 'the owner''s'.
	table := dictionary instVarNamed: 'array'.
	table at: ((1 to: table size) detect: [ :i | (table at: i) notNil ]) put: association.
	borrowed := region registerSubregionContaining: { association }.
	self assert: 'the owner''s' equals: (self associationsIn: dictionary) first value.
	TaskScope run: [ :scope |
		scope
			fork: [
				association instVarAt: 2 put: 'the borrower''s'.
				Checkpoint reach: #associationWritten.
				Checkpoint await: #dictionaryDescribed ]
			under: (BorrowRequest exclusive: borrowed).
		Checkpoint await: #associationWritten.
		self should: [ association instVarAt: 2 ] raise: AccessSuspended.
		self assert: (self associationsIn: dictionary) first isUnreadable.
		self assert: #Association equals: (self associationsIn: dictionary) first className.
		self assert: 1 equals: ((self describe: dictionary) fieldAt: #size).
		Checkpoint reach: #dictionaryDescribed.
		scope join ].
	self assert: 'the borrower''s' equals: (self associationsIn: dictionary) first value
]

{ #category : #fixture }
ExportProjectionTest >> associationsIn: aDictionary [
	^ (self describe: aDictionary) fieldAt: #associations
]

{ #category : #tests }
ExportProjectionTest >> testAProjectionOfASharedRegionsObjectReadsInTheExportersView [
	"ADR-019 L.3, J.3 (§4.14.5, §19.2; WS-X1.2): an object of a shared region of ordinary objects,
	allocated in it by selection, is described as a region-0 object is: the attempt's own write at
	its abort boundary and in a FailureDescription of: it runs, the committed value outside any
	transaction while another transaction holds a tentative write."
	| region report |
	region := SharedRegion create.
	report := region allocateDuring: [ ProjectionReportFixture source: 'committed' errors: nil tree: nil ].
	self
		assert: #('aborted' 'committed' 'inside' 'inside' 'later') asArray
		equals: (self sourcesProjecting: report)
]

{ #category : #tests }
ExportProjectionTest >> testARegionZeroProjectionReadACommitInvalidatedRetriesTheTransaction [
	"ADR-019 L.3, D.3, B.6 (§19.2: 'internal conflict retries do not export application failure
	descriptions'; WS-X1.2): a projection's read of a region-0 slot joins the attempt's view, so a
	commit that changed a slot the attempt had read makes the read fail its extension; the first
	attempt exports nothing — the handler outside runs once —, retries, and the second attempt
	delivers its own view: the new source, in the message text it signalled and in the projection."
	ProjectionRegionZeroFixture reset.
	[ self assert: 'concurrent' -> 'concurrent' equals: (self projectionRetryOver: ProjectionRegionZeroFixture report).
	  self assert: 2 equals: (self arrivalsAt: #projecting).
	  self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	  self assert: 1 equals: (self arrivalsAt: #delivered).
	  self assert: 'concurrent' equals: ProjectionRegionZeroFixture report source ]
		ensure: [ ProjectionRegionZeroFixture reset ]
]

{ #category : #tests }
ExportProjectionTest >> testASharedRegionProjectionReadACommitInvalidatedRetriesTheTransaction [
	"ADR-019 L.3, D.3, J.3 (WS-X1.2): the same over an object of a shared region of ordinary
	objects: the retried attempt exports nothing, the second delivers the committed source."
	| region report |
	region := SharedRegion create.
	report := region allocateDuring: [ ProjectionReportFixture source: 'committed' errors: nil tree: nil ].
	self assert: 'concurrent' -> 'concurrent' equals: (self projectionRetryOver: report).
	self assert: 2 equals: (self arrivalsAt: #projecting).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 1 equals: (self arrivalsAt: #delivered).
	self assert: 'concurrent' equals: report source
]

{ #category : #tests }
ExportProjectionTest >> testARawDescriptionPrintsAsAnyObject [
	"§28.2: basicNew answers an object with nil in every field, for a class that the runtime alone fills
	as for any other. printString answers its class then."
	{ FailureDescription -> 'a FailureDescription'.
		ProjectedDescription -> 'a ProjectedDescription'.
		AnswerPlanEntry -> 'an AnswerPlanEntry'.
		CancellationDescription -> 'a CancellationDescription' } do: [ :each |
			self assert: each value equals: each key basicNew printString ].
	self assert: ((FailureDescription of: ZeroDivide new) printString beginsWith: 'a FailureDescription(typed #ZeroDivide')
]
