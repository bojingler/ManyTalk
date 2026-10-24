"I am one token of a source as the Scanner classifies it, materialised as a value for tests, tools
and fixtures (Scanner tokensOf:); the Parser itself streams the scanner's token state without
allocating me. kind is one of the token classes of mt_syntax::lexer::TokenKind, named in Scanner's
class comment; start and end are the byte offsets the token covers in the UTF-8 encoding of the
source (0-based, half-open, as a Rust Span); line and column the one-based position of its first
character; text the covered source text (empty for #eof)."
Class {
	#name : #Token,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #kind, #start, #end, #line, #column, #text ],
	#equalityKey : [ #kind, #start, #end ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
Token class >> kind: aSymbol start: aStart end: anEnd line: aLine column: aColumn text: aString [
	^ self basicNew setKind: aSymbol start: aStart end: anEnd line: aLine column: aColumn text: aString; complete
]

{ #category : #initialization }
Token >> setKind: aSymbol start: aStart end: anEnd line: aLine column: aColumn text: aString [
	kind := aSymbol.
	start := aStart.
	end := anEnd.
	line := aLine.
	column := aColumn.
	text := aString
]

{ #category : #accessing }
Token >> kind [
	^ kind
]

{ #category : #accessing }
Token >> start [
	^ start
]

{ #category : #accessing }
Token >> end [
	^ end
]

{ #category : #accessing }
Token >> line [
	^ line
]

{ #category : #accessing }
Token >> column [
	^ column
]

{ #category : #accessing }
Token >> text [
	^ text
]

{ #category : #printing }
Token >> printOn: aStream [
	aStream nextPutAll: 'Token('; print: kind; space; print: text; space; print: start; nextPut: $-; print: end; nextPut: $)
]
