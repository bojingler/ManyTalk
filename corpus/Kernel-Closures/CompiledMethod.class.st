"I am the executable form of a method: bytecode, literals, the selector and the class I was
installed in, plus my pragmas (spec §28.3: methods are validated resources; installing or
removing me is a code-modification boundary), my protocol (category, the Tonel method category
browsers group selectors by) and, in an image built with sources, my source text (sourceCode).
I am runtime-protected; the accessors are primitives and every one of them is an immutable read
(§28.1 logical reflection). pragmas answers an Array of Associations from pragma selector to
argument Array, for instance #conforms: -> #('F-34.3-047'), which is how the conformance runner
finds its rows; the primitive: declaration is not among them and is answered by primitiveName."
Class {
	#name : #CompiledMethod,
	#superclass : #IdentityObject,
	#category : 'Kernel-Closures'
}

{ #category : #'instance creation' }
CompiledMethod class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
CompiledMethod >> selector [
	<primitive: #methodSelector>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> methodClass [
	"The class (or metaclass) the method was compiled for."
	<primitive: #methodClass>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> numArgs [
	<primitive: #methodNumArgs>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> pragmas [
	"An Array of Associations, pragma selector -> Array of literal arguments, in source order."
	<primitive: #methodPragmas>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> pragmaAt: aSymbol [
	"The argument Array of the first pragma with selector aSymbol, or nil."
	self pragmas do: [ :each | each key == aSymbol ifTrue: [ ^ each value ] ].
	^ nil
]

{ #category : #accessing }
CompiledMethod >> primitiveName [
	"The symbolic name from the primitive: declaration of the method, or nil when it has none
	(the declaration is not among pragmas)."
	<primitive: #methodPrimitiveName>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> category [
	"The protocol the method was filed under in its source ({ #category : #accessing }), as a
	Symbol, or nil for a method compiled without one (a doit)."
	<primitive: #methodCategory>
	self primitiveFailed
]

{ #category : #accessing }
CompiledMethod >> sourceCode [
	"The source text of the method (pattern and body) as a String, or nil in an image built
	without sources (manytalk build --no-sources)."
	<primitive: #methodSource>
	self primitiveFailed
]

{ #category : #testing }
CompiledMethod >> hasPragma: aSymbol [
	^ (self pragmaAt: aSymbol) notNil
]

{ #category : #printing }
CompiledMethod >> printOn: aStream [
	aStream print: self methodClass; nextPutAll: '>>'; nextPutAll: self selector
]
