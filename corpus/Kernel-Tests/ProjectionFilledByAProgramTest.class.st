"A ProjectedDescription that a program has filled itself (spec §19.4, §19.5, §19.11.6; ADR-016 §3 and its amendment
of 2026-12-27). A program can make an object of the class by reflection and put anything into it. Where it may not
cross as the value that it is, it is described again as the encoder describes its own descriptions. Whatever it holds
that the encoder would not have put there makes it an object like any other, of a class without a projection.

Each method in the protocol 'filled' makes one, in the scope or the process that fails, and lets it hold an object
that ends there, so that it does not cross as itself. ways and leaving:by: take it out of there."
Class {
	#name : #ProjectionFilledByAProgramTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixtures }
ProjectionFilledByAProgramTest class >> filled: aBlock [
	"A description of a ProjectionKeepingFixture, as the encoder makes it, but for what aBlock puts in. The object that it
	keeps belongs to the scope that fails."
	| own |
	own := ProjectedDescription basicNew.
	own
		instVarNamed: 'projection' put: (ExportProjection for: ProjectionKeepingFixture);
		instVarNamed: 'className' put: #Own;
		instVarNamed: 'marks' put: 0;
		instVarNamed: 'fieldNames' put: { #kept } asReadOnlyCopy;
		instVarNamed: 'fieldValues' put: { OrderedCollection with: 7 } asReadOnlyCopy.
	aBlock value: own.
	own complete.
	^ own
]

{ #category : #fixtures }
ProjectionFilledByAProgramTest class >> named: anArray holding: another [
	^ self filled: [ :own |
		own
			instVarNamed: 'fieldNames' put: anArray asReadOnlyCopy;
			instVarNamed: 'fieldValues' put: another asReadOnlyCopy ]
]

{ #category : #fixtures }
ProjectionFilledByAProgramTest class >> collectionNamed: anArray holding: another [
	"The same with the projection of a kernel class."
	^ self filled: [ :own |
		own
			instVarNamed: 'projection' put: (ExportProjection for: OrderedCollection);
			instVarNamed: 'fieldNames' put: anArray asReadOnlyCopy;
			instVarNamed: 'fieldValues' put: another asReadOnlyCopy ]
]

{ #category : #fixtures }
ProjectionFilledByAProgramTest class >> symbolOfItsOwn: aString [
	"A completed Symbol that lies where this process allocates, and in no table."
	| own |
	own := Symbol basicNew: aString asByteArray size.
	aString asByteArray doWithIndex: [ :byte :index | own basicAt: index put: byte ].
	own complete.
	^ own
]

{ #category : #fixtures }
ProjectionFilledByAProgramTest class >> bufferOf: aString [
	"An object with the bytes of aString, which is neither text nor a value."
	| own |
	own := ByteBuffer new: aString size.
	aString asByteArray doWithIndex: [ :byte :index | own at: index put: byte ].
	^ own
]

{ #category : #fixtures }
ProjectionFilledByAProgramTest class >> ways [
	"Out of a transaction, out of a closed child and the transaction around it, and out of a process."
	^ #(#transaction #child #process)
]

{ #category : #fixtures }
ProjectionFilledByAProgramTest class >> leaving: aSelector by: aSymbol [
	"What an observer outside gets of the object that the method aSelector makes inside."
	aSymbol = #process ifFalse: [
		^ ProjectionAtFurtherBoundariesTest
			reportOf: [ self perform: aSelector ]
			beyond: (aSymbol = #transaction ifTrue: [ 1 ] ifFalse: [ 2 ]) ].
	^ [ [ (ProjectionFailureFixture report: (ProjectionFilledByAProgramTest perform: aSelector)) signal ] future value ]
		on: ProjectionFailureFixture
		do: [ :e | e return: e report ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> nothingOdd [
	^ self filled: [ :own | ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> anObjectAsName [
	^ self named: { OrderedCollection with: 7 } holding: { 5 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> theObjectItselfAsName [
	| hidden |
	hidden := OrderedCollection with: 7.
	^ self named: { hidden } holding: { hidden }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aStringAsName [
	^ self named: { 'kept' } holding: { OrderedCollection with: 7 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aBufferAsName [
	^ self named: { self bufferOf: 'kept' } holding: { 5 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> anotherName [
	^ self named: { #kept. #neverDeclared } holding: { 5. OrderedCollection with: 7 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aNameTwice [
	^ self named: { #kept. #kept } holding: { 5. OrderedCollection with: 7 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> namesInAnotherOrder [
	^ self named: { #made. #kept } holding: { 5. OrderedCollection with: 7 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> anObjectAsNameInACollection [
	"The value counts nothing in the payload, being an immediate."
	^ self collectionNamed: { OrderedCollection with: 7 } holding: { 1 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aBufferAsNameInACollection [
	"Its bytes are those of a name that the kernel's projections list."
	^ self collectionNamed: { self bufferOf: 'size' } holding: { 1 }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aNameOfAnotherCollection [
	^ self collectionNamed: { #size. #associations } holding: { 1. { OrderedCollection with: 7 } asReadOnlyCopy }
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> manyNamesInACollection [
	"Many times what a payload may hold, if each counted."
	| names values |
	names := Array new: 100000.
	names atAllPut: #size.
	values := Array new: 100000.
	values atAllPut: 1.
	values at: 1 put: (OrderedCollection with: 7).
	^ self collectionNamed: names holding: values
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> anObjectAsClassName [
	^ self filled: [ :own | own instVarNamed: 'className' put: (OrderedCollection with: 7) ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aProjectionOfItsOwn [
	^ self filled: [ :own | | projection |
		projection := ExportProjection basicNew.
		projection
			instVarNamed: 'projectedClass' put: ProjectionKeepingFixture;
			instVarNamed: 'fields' put: { { #kept. #projection } asReadOnlyCopy } asReadOnlyCopy.
		own instVarNamed: 'projection' put: projection ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> anObjectAsReason [
	^ self filled: [ :own | own instVarNamed: 'marks' put: 1; instVarNamed: 'truncation' put: (OrderedCollection with: 7) ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aBufferAsReason [
	^ self filled: [ :own | own instVarNamed: 'marks' put: 1; instVarNamed: 'truncation' put: (self bufferOf: 'nodes') ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> marksThatThereAreNone [
	^ self filled: [ :own | own instVarNamed: 'marks' put: -5 ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> symbolsOfItsOwn [
	"A Symbol is a value: nobody can tell one of the program's own from the interned one (§1.1)."
	^ self filled: [ :own |
		own
			instVarNamed: 'className' put: (self symbolOfItsOwn: 'Own');
			instVarNamed: 'fieldNames' put: { self symbolOfItsOwn: 'kept' } asReadOnlyCopy;
			instVarNamed: 'marks' put: 1;
			instVarNamed: 'truncation' put: (self symbolOfItsOwn: 'nodes') ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> symbolsOfItsOwnInACollection [
	^ self filled: [ :own |
		own
			instVarNamed: 'projection' put: (ExportProjection for: OrderedCollection);
			instVarNamed: 'className' put: (self symbolOfItsOwn: 'Own');
			instVarNamed: 'fieldNames' put: { self symbolOfItsOwn: 'size'. self symbolOfItsOwn: 'elements' } asReadOnlyCopy;
			instVarNamed: 'fieldValues' put: { 1. { OrderedCollection with: 7 } asReadOnlyCopy } asReadOnlyCopy ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aClassNameNobodyKnows [
	"The name is put together here, so that no literal has it."
	^ self filled: [ :own | own instVarNamed: 'className' put: (self symbolOfItsOwn: 'Nobody' , 'Knows' , 'ThisName') ]
]

{ #category : #filled }
ProjectionFilledByAProgramTest class >> aLongClassNameInALimit [
	"Longer than the bytes that the holder's projection allows for all that it holds."
	^ ProjectionBoundedKeepingFixture
		kept: nil
		made: (self filled: [ :own |
			own instVarNamed: 'className' put: (self symbolOfItsOwn: (String new: 5000 withAll: $x)) ])
]

{ #category : #asserting }
ProjectionFilledByAProgramTest >> assert: aString isWhatLeaves: aSelector [
	"By every way, and after a collection as well."
	ProjectionFilledByAProgramTest ways do: [ :way | | report |
		report := ProjectionFilledByAProgramTest leaving: aSelector by: way.
		2 timesRepeat: [ | shape |
			shape := ProjectionAtFurtherBoundariesTest shapeOf: report.
			self assert: aString = shape description: aSelector asString , ' by ' , way , ': ' , shape.
			RuntimeDiagnostics collectGarbage ] ]
]

{ #category : #tests }
ProjectionFilledByAProgramTest >> testWhatTheEncoderCouldHaveMadeIsDescribedAgain [
	"The object that it holds ends with the scope, or belongs to the process, and is described."
	self
		assert: 'Own#()(kept: OrderedCollection#()(size: 1. elements: {7. }. ). )'
		isWhatLeaves: #nothingOdd
]

{ #category : #tests }
ProjectionFilledByAProgramTest >> testANameThatIsNoneTakesNoReferenceOutside [
	"§19.4, §19.5. The names of the fields are those that the projection declares, or the kernel's for the kind of
	collection, in their order and each once. With anything else in their place it is no description."
	#(#anObjectAsName #theObjectItselfAsName #aStringAsName #aBufferAsName #anotherName #aNameTwice #namesInAnotherOrder
		#anObjectAsNameInACollection #aBufferAsNameInACollection #aNameOfAnotherCollection) do: [ :each |
			self assert: 'ProjectedDescription#(#noProjection)' isWhatLeaves: each ]
]

{ #category : #tests }
ProjectionFilledByAProgramTest >> testNamesDoNotEscapeTheLimitsOfThePayload [
	"§19.8: a size counts nothing, and there is one."
	self assert: 'ProjectedDescription#(#noProjection)' isWhatLeaves: #manyNamesInACollection
]

{ #category : #tests }
ProjectionFilledByAProgramTest >> testTheOtherFieldsHoldWhatTheEncoderPutsThere [
	#(#anObjectAsClassName #aProjectionOfItsOwn #anObjectAsReason #aBufferAsReason #marksThatThereAreNone) do: [ :each |
		self assert: 'ProjectedDescription#(#noProjection)' isWhatLeaves: each ]
]

{ #category : #tests }
ProjectionFilledByAProgramTest >> testASymbolOfTheProgramsOwnStandsForTheInternedOne [
	"It lies in the scope that ends, and must not leave it either."
	self
		assert: 'Own#(#truncated)nodes(kept: OrderedCollection#()(size: 1. elements: {7. }. ). )'
		isWhatLeaves: #symbolsOfItsOwn.
	self
		assert: 'Own#()(size: 1. elements: {OrderedCollection#()(size: 1. elements: {7. }. ). }. )'
		isWhatLeaves: #symbolsOfItsOwnInACollection.
	self
		assert: 'NobodyKnowsThisName#()(kept: OrderedCollection#()(size: 1. elements: {7. }. ). )'
		isWhatLeaves: #aClassNameNobodyKnows
]

{ #category : #tests }
ProjectionFilledByAProgramTest >> testAClassNameThatNobodyKnowsCounts [
	"§19.8: it is told within the limits, like any other text that a program has made."
	self
		assert: 'ProjectionBoundedKeepingFixture#()(kept: nil. made: ProjectedDescription#(#noProjection). )'
		isWhatLeaves: #aLongClassNameInALimit
]
