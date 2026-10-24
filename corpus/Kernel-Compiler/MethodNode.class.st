"I am a parsed method definition (mt_syntax::ast::MethodNode): the selector (a Symbol: foo, +,
at:put:), the arguments (VariableNodes, one per keyword part or one for a binary selector), the
pragmas in source order whether written before or after the temporaries, the body (a SequenceNode
of temporaries and statements), the spans of every comment (Associations start -> end, in source
order) and the source String I was parsed from, which PolicyRules and the back end need for the
line and column of what they report. My span runs from the first token of the pattern to the last
token of the body. temporaries and statements answer the body's."
Class {
	#name : #MethodNode,
	#superclass : #ProgramNode,
	#instVars : [ 'selector', 'arguments', 'pragmas', 'body', 'comments', 'source' ],
	#category : 'Kernel-Compiler'
}

{ #category : #'instance creation' }
MethodNode class >> selector: aSymbol arguments: anArray pragmas: pragmaNodes body: aSequenceNode comments: commentSpans source: aString start: aStart end: anEnd [
	^ self new setSelector: aSymbol arguments: anArray pragmas: pragmaNodes body: aSequenceNode comments: commentSpans source: aString; setStart: aStart end: anEnd; yourself
]

{ #category : #initialization }
MethodNode >> setSelector: aSymbol arguments: anArray pragmas: pragmaNodes body: aSequenceNode comments: commentSpans source: aString [
	selector := aSymbol.
	arguments := anArray.
	pragmas := pragmaNodes.
	body := aSequenceNode.
	comments := commentSpans.
	source := aString
]

{ #category : #accessing }
MethodNode >> selector [
	^ selector
]

{ #category : #accessing }
MethodNode >> arguments [
	"The argument names as VariableNodes, an Array."
	^ arguments
]

{ #category : #accessing }
MethodNode >> numArgs [
	^ arguments size
]

{ #category : #accessing }
MethodNode >> pragmas [
	"The PragmaNodes in source order, an Array."
	^ pragmas
]

{ #category : #accessing }
MethodNode >> body [
	"The SequenceNode of the declared temporaries and the statements."
	^ body
]

{ #category : #accessing }
MethodNode >> temporaries [
	^ body temporaries
]

{ #category : #accessing }
MethodNode >> statements [
	^ body statements
]

{ #category : #accessing }
MethodNode >> comments [
	"The spans of the comments, Associations start -> end in source order, an Array."
	^ comments
]

{ #category : #accessing }
MethodNode >> source [
	"The source text the method was parsed from."
	^ source
]

{ #category : #accessing }
MethodNode >> primitivePragma [
	"The primitive: pragma, or nil."
	^ pragmas detect: [ :each | each isPrimitive ] ifNone: [ nil ]
]

{ #category : #testing }
MethodNode >> isMethodNode [
	^ true
]

{ #category : #printing }
MethodNode >> printOn: aStream [
	aStream nextPutAll: 'method '; nextPutAll: selector asString.
	arguments do: [ :each | aStream space; print: each ].
	pragmas do: [ :each | aStream space; print: each ].
	aStream space; print: body
]
