"I am a ^ statement (mt_syntax::ast::Statement::Return): a method return, non-local inside a block.
My span runs from the ^ to the end of the returned expression. A statement after me in the same
sequence, or my appearance as a brace-array element, parses and is rejected by PolicyRules
(ADR-004)."
Class {
	#name : #ReturnNode,
	#superclass : #ProgramNode,
	#instVars : [ 'value' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
ReturnNode class >> value: aNode start: aStart end: anEnd [
	^ self new setValue: aNode; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
ReturnNode >> setValue: aNode [
	value := aNode
]

{ #category : #accessing }
ReturnNode >> value [
	"The returned expression."
	^ value
]

{ #category : #testing }
ReturnNode >> isReturnNode [
	^ true
]

{ #category : #printing }
ReturnNode >> printOn: aStream [
	aStream nextPutAll: '(^ '; print: value; nextPut: $)
]
