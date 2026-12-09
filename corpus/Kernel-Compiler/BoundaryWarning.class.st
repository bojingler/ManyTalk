"I am one boundary-capture warning of BoundaryRules (slice A13; ADR-021 B.1), the mirror of
mt_compiler::boundaries::BoundaryWarning: the span of the block literal (start, end, byte offsets
into the method's source), the operation's selector, what was found — check #mutableCells with the
names of the var cells no literal plan snapshots, or #selfReference with the instance variables
through which the block reaches self —, and the message naming what is captured, why it fails and
what to write instead, word for word the Rust compiler's. textIn: aSource renders me as manytalk
build and lint print a warning, `line:column: message`, with the position counted in the source
(Scanner lineAndColumnOf:in:); textsOf:in: renders a method's warnings with their positions counted
in one pass (Scanner linesAndColumnsOf:in:, slice WS-K78). A value."
Class {
	#name : #BoundaryWarning,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #start, #end, #selector, #check, #names, #message ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
BoundaryWarning class >> start: aStart end: anEnd selector: aSelector check: aCheck names: aCollection message: aString [
	^ self basicNew setStart: aStart end: anEnd selector: aSelector check: aCheck names: aCollection asArray asReadOnlyCopy message: aString; complete
]

{ #category : #printing }
BoundaryWarning class >> textsOf: someWarnings in: aSource [
	"The textIn: of each of someWarnings, the warnings of the method aSource, in their order: the
	positions counted in one pass over the source, where textIn: for each would count from its
	start once per warning (slice WS-K78)."
	| warnings positions |
	warnings := someWarnings asArray.
	warnings isEmpty ifTrue: [ ^ Array new ].
	positions := Scanner linesAndColumnsOf: (warnings collect: [ :each | each start ]) in: aSource.
	^ (1 to: warnings size) asArray collect: [ :index | (warnings at: index) textAt: (positions at: index) ]
]

{ #category : #initialization }
BoundaryWarning >> setStart: aStart end: anEnd selector: aSelector check: aCheck names: anArray message: aString [
	start := aStart.
	end := anEnd.
	selector := aSelector.
	check := aCheck.
	names := anArray.
	message := aString
]

{ #category : #accessing }
BoundaryWarning >> start [
	^ start
]

{ #category : #accessing }
BoundaryWarning >> end [
	^ end
]

{ #category : #accessing }
BoundaryWarning >> selector [
	"The boundary operation's selector."
	^ selector
]

{ #category : #accessing }
BoundaryWarning >> check [
	"#mutableCells or #selfReference."
	^ check
]

{ #category : #accessing }
BoundaryWarning >> names [
	"The captured var cells, or the instance variables self is reached through."
	^ names
]

{ #category : #accessing }
BoundaryWarning >> message [
	^ message
]

{ #category : #accessing }
BoundaryWarning >> lineAndColumnIn: aSource [
	"{ line. column } of the block literal in the method's source."
	^ Scanner lineAndColumnOf: start in: aSource
]

{ #category : #accessing }
BoundaryWarning >> textIn: aSource [
	"line:column: message, as the build's warning reads within the method."
	^ self textAt: (self lineAndColumnIn: aSource)
]

{ #category : #accessing }
BoundaryWarning >> textAt: aPosition [
	"line:column: message for the { line. column } aPosition."
	^ (aPosition at: 1) printString , ':' , (aPosition at: 2) printString , ': ' , message
]

{ #category : #printing }
BoundaryWarning >> printOn: aStream [
	aStream nextPutAll: 'BoundaryWarning('; nextPutAll: check asString; nextPutAll: ' in #'; nextPutAll: selector asString; nextPut: $)
]
