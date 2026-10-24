"I am one boundary-capture warning of BoundaryRules (slice A13; ADR-021 B.1), the mirror of
mt_compiler::boundaries::BoundaryWarning: the span of the block literal (start, end, byte offsets
into the method's source), the operation's selector, what was found — check #mutableCells with the
names of the var cells no literal plan snapshots, or #selfReference with the instance variables
through which the block reaches self —, and the message naming what is captured, why it fails and
what to write instead, word for word the Rust compiler's. textIn: aSource renders me as manytalk
build and lint print a warning, `line:column: message`, with the position counted in the source
(Scanner lineAndColumnOf:in:). A value."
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
	| position |
	position := self lineAndColumnIn: aSource.
	^ (position at: 1) printString , ':' , (position at: 2) printString , ': ' , message
]

{ #category : #printing }
BoundaryWarning >> printOn: aStream [
	aStream nextPutAll: 'BoundaryWarning('; nextPutAll: check asString; nextPutAll: ' in #'; nextPutAll: selector asString; nextPut: $)
]
