"I am a parsed doit (mt_syntax::ast::DoItNode): an expression sequence evaluated on its own —
optional temporaries and statements, ^ returns included — as Parser parseDoIt: answers it, with the
spans of its comments and the source String. A doit compiles under the #immutable temporaries
policy whatever the package (ADR-012 §6); the back end's compiler answers the value of my last
statement (compile_doit)."
Class {
	#name : #DoItNode,
	#superclass : #ProgramNode,
	#instVars : [ 'body', 'comments', 'source' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
DoItNode class >> body: aSequenceNode comments: commentSpans source: aString start: aStart end: anEnd [
	^ self new setBody: aSequenceNode comments: commentSpans source: aString; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
DoItNode >> setBody: aSequenceNode comments: commentSpans source: aString [
	body := aSequenceNode.
	comments := commentSpans.
	source := aString
]

{ #category : #accessing }
DoItNode >> body [
	^ body
]

{ #category : #accessing }
DoItNode >> temporaries [
	^ body temporaries
]

{ #category : #accessing }
DoItNode >> statements [
	^ body statements
]

{ #category : #accessing }
DoItNode >> comments [
	^ comments
]

{ #category : #accessing }
DoItNode >> source [
	^ source
]

{ #category : #testing }
DoItNode >> isDoItNode [
	^ true
]

{ #category : #printing }
DoItNode >> printOn: aStream [
	aStream nextPutAll: 'doit '; print: body
]
