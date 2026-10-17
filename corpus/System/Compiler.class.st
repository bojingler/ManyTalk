"I am the in-image face of the compiler. At stage 1 the compiler is hosted in Rust (mt-compiler,
decision D2) and reached through a primitive; Compiler evaluate: 'expression' compiles the
String as a doit in the global scope and evaluates it in the current process, answering its
value. Syntax and scope errors signal CompilationError, whose description names the position
and the problem; runtime errors are the ordinary exceptions of the evaluated code. Evaluation
is an ordinary send: the code runs with the caller's authority, allocation domain and handlers.
The in-image compiler of a later milestone replaces the primitive behind the same message."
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
