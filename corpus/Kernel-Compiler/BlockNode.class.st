"I am a block literal [ :x | | t | ... ] (mt_syntax::ast::BlockNode): the parameters (VariableNodes)
and the body (a SequenceNode of temporaries and statements). My span runs from [ to ] inclusive,
widened to the parentheses when I am parenthesised. Whether I am inlined (the ifTrue:-family, the
while-forms, to:do:, and:/or:, a binding block of the value:-family, ADR-004, and since slice
WS-K90 an arm of the ifNil:-family) is the back end's decision; the tree records the literal."
Class {
	#name : #BlockNode,
	#superclass : #ProgramNode,
	#instVars : [ 'arguments', 'body' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
BlockNode class >> arguments: anArray body: aSequenceNode start: aStart end: anEnd [
	^ self new setArguments: anArray body: aSequenceNode; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
BlockNode >> setArguments: anArray body: aSequenceNode [
	arguments := anArray.
	body := aSequenceNode
]

{ #category : #accessing }
BlockNode >> arguments [
	"The block parameters as VariableNodes, an Array."
	^ arguments
]

{ #category : #accessing }
BlockNode >> numArgs [
	^ arguments size
]

{ #category : #accessing }
BlockNode >> body [
	^ body
]

{ #category : #accessing }
BlockNode >> temporaries [
	^ body temporaries
]

{ #category : #accessing }
BlockNode >> statements [
	^ body statements
]

{ #category : #testing }
BlockNode >> isBlockNode [
	^ true
]

{ #category : #printing }
BlockNode >> printOn: aStream [
	"[n args, m temps, k stmts], the form of the Rust parser's tests."
	aStream nextPut: $[; print: arguments size; nextPutAll: ' args, '; print: body temporaries size; nextPutAll: ' temps, '; print: body statements size; nextPutAll: ' stmts]'
]
