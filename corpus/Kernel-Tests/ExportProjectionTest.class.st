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
length, depth and nodes, cycles and the absence of aliasing, the absence of any message to the
described object (as F-34.3-175 for schemas) or of any constructor at reconstruction (as
F-34.3-176), descriptions crossing further boundaries as values, and the minimal failure on
exhaustion in the fault-injection build. Runs under both executors and in the parallel soak."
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

{ #category : #tests }
ExportProjectionTest >> testEstablishedProjectionsAreDescriptors [
	| projection |
	projection := ExportProjection for: ProjectionReportFixture.
	self assert: projection notNil.
	self assert: projection projectedClass == ProjectionReportFixture.
	self assert: projection fieldNames equals: #(#source #errors #tree).
	self assert: (projection fields collect: [ :pair | pair at: 2 ]) equals: #(#immutableText #projection #projection).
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
	self assert: projection fieldNames equals: #(#label #items).
	self assert: projection limits equals: { #depth -> 4 }.
	self assert: projection tagIdentity == projection.
	value := class fromFields: { 'run time'. OrderedCollection new add: 1; yourself }.
	d := self describe: value.
	self assert: d className == #ProjectionRunTimeValue.
	self assert: d projection == projection.
	self assert: (d fieldAt: #label) equals: 'run time'.
	self assert: ((d fieldAt: #items) fieldAt: #elements) equals: #(1).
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
	self assert: report fieldNames equals: #(#source #errors #tree).
	self assert: report marks isEmpty.
	self assert: (report fieldAt: #source) equals: 'x := 1 +'.
	errors := report fieldAt: #errors.
	self assert: errors className == #OrderedCollection.
	self assert: errors projection == (ExportProjection for: OrderedCollection).
	self assert: (errors fieldAt: #size) equals: 2.
	self assert: (errors fieldAt: #elements) equals: #('missing argument' #expectedExpression).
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
	self assert: d fieldNames equals: #(#source #errors #tree).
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
	self assert: opaque marks equals: #(#noProjection).
	self assert: opaque className == #ProjectionOpaqueFixture.
	self assert: opaque fieldNames isEmpty.
	self assert: opaque projection isNil.
	"A description that lists no fields holds no identity reference."
	self assert: (RuntimeDiagnostics isReferenceFree: opaque)
]

{ #category : #tests }
ExportProjectionTest >> testTruncationIsExplicit [
	"ProjectionBoundedFixture declares #depth 2, #bytes 8 and #sequenceLength 3."
	| inner outer d items nested |
	inner := ProjectionBoundedFixture text: nil items: nil next: (ProjectionBoundedFixture text: nil items: nil next: nil).
	outer := ProjectionBoundedFixture text: 'abcdefghij' items: (OrderedCollection new add: 1; add: 2; add: 3; add: 4; add: 5; yourself) next: inner.
	d := self describe: outer.
	"#bytes: the text is cut and the description says so."
	self assert: (d fieldAt: #text) equals: 'abcdefgh'.
	self assert: d isTruncated.
	self assert: d truncationReason == #bytes.
	"#sequenceLength: the first three elements and the whole size."
	items := d fieldAt: #items.
	self assert: (items fieldAt: #size) equals: 5.
	self assert: (items fieldAt: #elements) equals: #(1 2 3).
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
ExportProjectionTest >> testNodeBudgetTruncates [
	"ProjectionNodeBudgetFixture declares #nodes 6, counting every description and every encoded
	value: the fixture (1), its items field (2), the collection's description (3) and three
	elements (4 to 6); the fourth element no longer fits, and the collection says so."
	| d items |
	d := self describe: (ProjectionNodeBudgetFixture items: ((1 to: 10) inject: OrderedCollection new into: [ :all :each | all add: each; yourself ])).
	self deny: d isTruncated.
	items := d fieldAt: #items.
	self assert: (items fieldAt: #size) equals: 10.
	self assert: (items fieldAt: #elements) equals: #(1 2 3).
	self assert: items isTruncated.
	self assert: items truncationReason == #nodes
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
