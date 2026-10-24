"I am a lexical or syntactic error (kind #syntax), the mirror of mt_syntax::ParseError: the Scanner
signals me for an unterminated comment or string, a malformed number or an unexpected character,
the Parser for anything the grammar of ADR-004 does not accept, each with the Rust lexer's or
parser's own message and span, and ClassDefinitionReader for a malformed Tonel header (the messages
of mt_syntax::tonel). A ParseError is not a policy decision: what I reject, Pharo rejects too; the
ManyTalk policy on top of the permissive grammar is PolicyRules' and PolicyError's."
Class {
	#name : #ParseError,
	#superclass : #CompileError,
	#escapeSchema : { #tag : #ParseError, #delivery : #typed, #fields : { #messageText : #immutableText, #kind : #completedValue, #problem : #immutableText, #start : #completedValue, #end : #completedValue, #line : #completedValue, #column : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
ParseError class >> problem: aString start: aStart end: anEnd in: aSource [
	"An unsignalled syntax error about the bytes aStart..anEnd of aSource; the caller sends signal."
	^ self kind: #syntax problem: aString start: aStart end: anEnd in: aSource
]

{ #category : #'instance creation' }
ParseError class >> problem: aString start: aStart end: anEnd line: aLine column: aColumn [
	"An unsignalled syntax error with its position given; the caller sends signal."
	^ self kind: #syntax problem: aString start: aStart end: anEnd line: aLine column: aColumn
]
