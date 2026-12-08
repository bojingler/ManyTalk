"I am a compile error of the in-image compiler (ADR-021 B.1), the mirror of mt_compiler::error's
CompileError: what went wrong (problem), where in the source (start and end, byte offsets of the
UTF-8 encoding as the Rust Span counts them, 0-based and half-open) and the one-based line and
column of the start, counted in characters as Span::line_column counts them. My messageText is
'line:column: problem', the first line of CompileError::describe, which is also what Compiler
compile:in:classified: signals as a CompilationError today (slice M7.0): slice WS-B6.3's
MethodCompiler translates me into that CompilationError when it switches the façade (B.1), so a
caller of the façade keeps seeing one class.

kind names the category, the mirror of CompileErrorKind: #syntax (a ParseError, the scanner's or
the parser's), #policy (a PolicyError with its rule, ADR-004 and ADR-012 §2), and the kinds slice
WS-B6.2's back end signals through me directly, #undeclaredVariable, #duplicateVariable,
#invalidPragma, #limit and #verifier. An Error with a typed escape schema, reference-free: every
field is a Symbol, a String or an Integer."
Class {
	#name : #CompileError,
	#superclass : #Error,
	#instVars : [ 'kind', 'problem', 'start', 'end', 'line', 'column' ],
	#escapeSchema : { #tag : #CompileError, #delivery : #typed, #fields : { #messageText : #immutableText, #kind : #completedValue, #problem : #immutableText, #start : #completedValue, #end : #completedValue, #line : #completedValue, #column : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
CompileError class >> kind: aSymbol problem: aString start: aStart end: anEnd in: aSource [
	"An unsignalled error of kind aSymbol about the bytes aStart..anEnd of aSource (a String), its
	line and column counted from aSource; the caller sends signal."
	| lineAndColumn |
	lineAndColumn := Scanner lineAndColumnOf: aStart in: aSource.
	^ self new
		setKind: aSymbol
		problem: aString
		start: aStart
		end: anEnd
		line: (lineAndColumn at: 1)
		column: (lineAndColumn at: 2)
]

{ #category : #'instance creation' }
CompileError class >> kind: aSymbol problem: aString start: aStart end: anEnd line: aLine column: aColumn [
	"An unsignalled error with its position given; the caller sends signal."
	^ self new setKind: aSymbol problem: aString start: aStart end: anEnd line: aLine column: aColumn
]

{ #category : #initialization }
CompileError >> setKind: aSymbol problem: aString start: aStart end: anEnd line: aLine column: aColumn [
	kind := aSymbol.
	problem := aString.
	start := aStart.
	end := anEnd.
	line := aLine.
	column := aColumn.
	messageText := line printString , ':' , column printString , ': ' , aString
]

{ #category : #accessing }
CompileError >> kind [
	"The category: #syntax, #policy, #undeclaredVariable, #duplicateVariable, #invalidPragma,
	#limit or #verifier (CompileErrorKind)."
	^ kind
]

{ #category : #accessing }
CompileError >> problem [
	"What went wrong, without the position (CompileError::message)."
	^ problem
]

{ #category : #accessing }
CompileError >> start [
	"The byte offset of the first byte the error refers to (0-based, as a Rust Span)."
	^ start
]

{ #category : #accessing }
CompileError >> end [
	"The byte offset one past the last byte the error refers to; equal to start for a position."
	^ end
]

{ #category : #accessing }
CompileError >> line [
	"The one-based line of start."
	^ line
]

{ #category : #accessing }
CompileError >> column [
	"The one-based column of start, in characters."
	^ column
]

{ #category : #accessing }
CompileError >> excerptIn: aSource [
	"The text of aSource the error refers to (Span::slice), for tests and reports."
	^ Scanner textOf: aSource from: start to: end
]

{ #category : #testing }
CompileError >> isPolicy [
	^ kind == #policy
]

{ #category : #testing }
CompileError >> isSyntax [
	^ kind == #syntax
]

{ #category : #accessing }
CompileError >> description [
	^ messageText
]

{ #category : #accessing }
CompileError >> signalerText [
	"None beside the description: my messageText is my whole description, which a report shows
	without my class's name (PackageManager's refusals, ToolSession's failure texts; slice
	WS-L1a)."
	^ nil
]

{ #category : #printing }
CompileError >> printOn: aStream [
	aStream nextPutAll: self class name; nextPut: $(; nextPutAll: messageText; nextPut: $)
]
