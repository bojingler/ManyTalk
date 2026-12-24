"I am a literal array #( ... ) or a nested ( ... ) inside one (mt_syntax::ast::Literal::Array):
my elements are LiteralNodes and nested LiteralArrayNodes in order, as the Smalltalk-80 rules and
Pharo's tolerances read them — bare words are symbols, adjacent keyword parts and a trailing
identifier form one symbol (#(at:put: a:b)), a binary selector not fused with a number is a
symbol, and the punctuation . ; ^ : := [ ] { } becomes a symbol too. The compiled code carries a
LiteralArray, a completed value (spec §1.11; ADR-042), which the back end builds from the elements'
values (literalValue); a scaled decimal among the elements that the Rust lowering refuses (one written
with a radix or with a scale above 1000) is refused there too."
Class {
	#name : #LiteralArrayNode,
	#superclass : #ProgramNode,
	#instVars : [ 'elements' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
LiteralArrayNode class >> elements: anArray start: aStart end: anEnd [
	^ self new setElements: anArray; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
LiteralArrayNode >> setElements: anArray [
	elements := anArray
]

{ #category : #accessing }
LiteralArrayNode >> elements [
	"The element literals, an Array of LiteralNodes and LiteralArrayNodes."
	^ elements
]

{ #category : #accessing }
LiteralArrayNode >> literalValue [
	"The LiteralArray of the elements' values, inner arrays before outer ones; nil for a scaled
	decimal element the back end refuses."
	^ (elements collect: [ :each | each isLiteralArrayNode ifTrue: [ each literalValue ] ifFalse: [ each value ] ]) asLiteralArray
]

{ #category : #testing }
LiteralArrayNode >> isLiteralArrayNode [
	^ true
]

{ #category : #printing }
LiteralArrayNode >> printOn: aStream [
	"#(n) with the number of elements, the form of the Rust parser's tests."
	aStream nextPutAll: '#('; print: elements size; nextPut: $)
]
