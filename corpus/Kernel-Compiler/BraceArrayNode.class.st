"I am a brace array { e1. e2 } (mt_syntax::ast::Expression::BraceArray), an Array built at run
time — Array with: e1 with: e2, sugar for a standard form (ADR-004). My elements are statements:
normally expressions, but Pharo accepts a ^ return as an element ({ 1. ^ 2 }) and so does the
Parser, for PolicyRules to reject. My span runs from { to } inclusive."
Class {
	#name : #BraceArrayNode,
	#superclass : #ProgramNode,
	#instVars : [ 'elements' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
BraceArrayNode class >> elements: anArray start: aStart end: anEnd [
	^ self new setElements: anArray; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
BraceArrayNode >> setElements: anArray [
	elements := anArray
]

{ #category : #accessing }
BraceArrayNode >> elements [
	"The element statements, an Array."
	^ elements
]

{ #category : #testing }
BraceArrayNode >> isBraceArrayNode [
	^ true
]

{ #category : #printing }
BraceArrayNode >> printOn: aStream [
	"{n} with the number of elements, the form of the Rust parser's tests."
	aStream nextPut: ${; print: elements size; nextPut: $}
]
