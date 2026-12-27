"Bytes that are no UTF-8, where the runtime makes a String or a Symbol of them (spec §1.9.1, §19.11.6). A completed
String or Symbol never holds any, but one under construction can, and so can the buffer of a StringBuilder. Whoever
asks for a value of such bytes gets the error that completing them signals, ValueConstructionError, in its own
process, where its handlers and cleanups run."
Class {
	#name : #BytesThatAreNoTextTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixtures }
BytesThatAreNoTextTest class >> underConstruction: aClass [
	"A String or a Symbol with two bytes that begin no character."
	^ (aClass basicNew: 2) basicAt: 1 put: 255; basicAt: 2 put: 200; yourself
]

{ #category : #fixtures }
BytesThatAreNoTextTest class >> builderOf: aByteArray count: anInteger [
	| builder |
	builder := StringBuilder new.
	builder instVarNamed: 'buffer' put: aByteArray; instVarNamed: 'byteCount' put: anInteger.
	^ builder
]

{ #category : #fixtures }
BytesThatAreNoTextTest class >> builders [
	"Bytes of no text, a count that ends within a character, and what a String under construction has left."
	^ {
		self builderOf: #[255 254 200 10] count: 4.
		self builderOf: 'aö' asByteArray count: 2.
		StringBuilder new nextPutAll: (self underConstruction: String); yourself }
]

{ #category : #fixtures }
BytesThatAreNoTextTest class >> signalWithBuilder: anInteger [
	^ (ProjectionFailureFixture report: (self builders at: anInteger)) signal
]

{ #category : #asserting }
BytesThatAreNoTextTest >> whatHappensIn: aBlock [
	"The class of the Error that aBlock signals, or its answer. A cleanup around it has run by then."
	| cleaned answer |
	cleaned := OrderedCollection new.
	answer := [ aBlock ensure: [ cleaned add: 1 ] ] on: Error do: [ :e | e return: e class ].
	self assert: 1 equals: cleaned size.
	^ answer
]

{ #category : #asserting }
BytesThatAreNoTextTest >> assertRefused: aBlock [
	self assert: (self whatHappensIn: aBlock) == ValueConstructionError
]

{ #category : #asserting }
BytesThatAreNoTextTest >> assertNoFieldsIn: aBlock [
	"aBlock lets the report of a failure out. It names the class and the projection, and has no text. A cleanup around
	aBlock has run before the handler gets it."
	| cleaned report |
	cleaned := OrderedCollection new.
	report := [ aBlock ensure: [ cleaned add: 1 ] ] on: ProjectionFailureFixture do: [ :e | e return: e report ].
	self assert: 1 equals: cleaned size.
	self assert: #StringBuilder equals: report className.
	self assert: (ExportProjection for: StringBuilder) == report projection.
	self assert: 0 equals: (report instVarNamed: 'fieldNames') size
]

{ #category : #tests }
BytesThatAreNoTextTest >> testAStringOfThemBecomesNoSymbol [
	self assertRefused: [ (BytesThatAreNoTextTest underConstruction: String) asSymbol ].
	self assertRefused: [ (BytesThatAreNoTextTest underConstruction: String) complete ]
]

{ #category : #tests }
BytesThatAreNoTextTest >> testASymbolOfThemBecomesNoString [
	self assertRefused: [ (BytesThatAreNoTextTest underConstruction: Symbol) asString ].
	self assertRefused: [ (BytesThatAreNoTextTest underConstruction: Symbol) printString ].
	self assertRefused: [ (BytesThatAreNoTextTest underConstruction: Symbol) displayString ]
]

{ #category : #tests }
BytesThatAreNoTextTest >> testAHandlerCanAnswerInTheirPlace [
	| symbol |
	symbol := [ (BytesThatAreNoTextTest underConstruction: String) asSymbol ]
		on: ValueConstructionError
		do: [ :e | e return: #other ].
	self assert: #other == symbol
]

{ #category : #tests }
BytesThatAreNoTextTest >> testASymbolOfThemIsNoSelector [
	| answer |
	answer := self whatHappensIn: [
		OrderedCollection new perform: (BytesThatAreNoTextTest underConstruction: Symbol) ].
	self assert: (answer isKindOf: Class).
	self assert: (answer includesBehavior: Error)
]

{ #category : #tests }
BytesThatAreNoTextTest >> testASymbolOfThemIsNoKey [
	"An unfinished value has no hash (§1.7.5), and no global has it for a name."
	| answer |
	answer := self whatHappensIn: [
		Dictionary new at: (BytesThatAreNoTextTest underConstruction: Symbol) put: 1 ].
	self assert: (answer isKindOf: Class).
	self assert: (answer includesBehavior: Error).
	self assertRefused: [ Smalltalk at: (BytesThatAreNoTextTest underConstruction: Symbol) put: 1 ]
]

{ #category : #tests }
BytesThatAreNoTextTest >> testALineOfThemOnTheTranscript [
	"A String is written, with U+FFFD for what is no character. A Symbol is made a String first."
	self assert: Transcript == (self whatHappensIn: [
		Transcript show: (BytesThatAreNoTextTest underConstruction: String); cr; yourself ]).
	self assertRefused: [ Transcript show: (BytesThatAreNoTextTest underConstruction: Symbol) ]
]

{ #category : #tests }
BytesThatAreNoTextTest >> testTheErrorCrossesTheBoundariesAsAnyOther [
	"Out of a process and out of a transaction. A handler and a cleanup in the other process run there."
	self assertRefused: [ [ (BytesThatAreNoTextTest underConstruction: String) asSymbol ] future value ].
	self assert: [ (BytesThatAreNoTextTest new whatHappensIn: [
		(BytesThatAreNoTextTest underConstruction: Symbol) printString ]) == ValueConstructionError ] future value.
	self assertRefused: [ Transaction atomic: [ (BytesThatAreNoTextTest underConstruction: String) asSymbol ] ]
]

{ #category : #tests }
BytesThatAreNoTextTest >> testBytesOfTextAreConvertedAsBefore [
	| text symbol |
	text := (String basicNew: 2) basicAt: 1 put: 97; basicAt: 2 put: 98; yourself.
	symbol := (Symbol basicNew: 2) basicAt: 1 put: 97; basicAt: 2 put: 98; yourself.
	self assert: #ab == text asSymbol.
	self assert: 'ab' equals: symbol asString
]

{ #category : #tests }
BytesThatAreNoTextTest >> testABuilderOfThemIsDescribedWithoutFields [
	"Out of a transaction and out of a process (ADR-016)."
	1 to: 3 do: [ :index |
		self assertNoFieldsIn: [ Transaction atomic: [ BytesThatAreNoTextTest signalWithBuilder: index ] ].
		self assertNoFieldsIn: [ [ BytesThatAreNoTextTest signalWithBuilder: index ] future value ] ]
]

{ #category : #tests }
BytesThatAreNoTextTest >> testABuilderOfThemIsDescribedInAFailureDescription [
	BytesThatAreNoTextTest builders do: [ :each |
		self assert: ((FailureDescription of: (ProjectionFailureFixture report: each)) isKindOf: FailureDescription) ]
]

{ #category : #tests }
BytesThatAreNoTextTest >> testABuilderOfTextIsDescribedWithIt [
	| report |
	report := [ Transaction atomic: [
		(ProjectionFailureFixture report: (StringBuilder new nextPutAll: 'aö'; yourself)) signal ] ]
			on: ProjectionFailureFixture
			do: [ :e | e return: e report ].
	self assert: 'aö' equals: ((report instVarNamed: 'fieldValues') at: 2)
]
