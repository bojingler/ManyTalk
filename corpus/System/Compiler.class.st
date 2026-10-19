"I am the in-image face of the compiler. At stage 1 the compiler is hosted in Rust (mt-compiler,
decision D2) and reached through a primitive; Compiler evaluate: 'expression' compiles the
String as a doit in the global scope and evaluates it in the current process, answering its
value. Syntax and scope errors signal CompilationError, whose description names the position
and the problem; runtime errors are the ordinary exceptions of the evaluated code. Evaluation
is an ordinary send: the code runs with the caller's authority, allocation domain and handlers.
Compiler warningsFor: 'expression' answers, without compiling anything into the image or running
it, the warnings evaluate: would have: a block literal sent to a boundary operation (future,
Task execute:, fork:, parallelCollect: and the other methods declaring <boundaryBlock:kind:>)
that captures a var cell its plan does not snapshot, or self of an identity object — each a
String naming the line, the column and the fix (slice A13); the web workspace shows them beside
the result. The in-image compiler of a later milestone replaces the primitives behind the same
messages."
Class {
	#name : #Compiler,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #'instance creation' }
Compiler class >> new [
	^ self shouldNotImplement
]

{ #category : #evaluating }
Compiler class >> evaluate: aString [
	"Compile aString as a doit and evaluate it; answer the value of its last statement."
	<primitive: #compilerEvaluate>
	^ CompilationError signal: 'cannot compile: ', aString
]

{ #category : #evaluating }
Compiler class >> evaluate: aString for: anObject [
	"Compile aString as a doit with anObject as self, in the scope of its class."
	<primitive: #compilerEvaluate>
	^ CompilationError signal: 'cannot compile: ', aString
]

{ #category : #checking }
Compiler class >> warningsFor: aString [
	"The boundary-capture warnings of evaluate: aString, as an Array of Strings (line:column and
	the fix); empty when there are none or aString does not compile."
	<primitive: #compilerWarnings>
	^ CompilationError signal: 'cannot check: ', aString
]

{ #category : #checking }
Compiler class >> warningsFor: aString for: anObject [
	"The boundary-capture warnings of evaluate: aString for: anObject."
	<primitive: #compilerWarnings>
	^ CompilationError signal: 'cannot check: ', aString
]
