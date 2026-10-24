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
the result.

Compiler compile: aString in: aBehavior classified: aSymbol (ADR-021 B.1) is the method twin of
evaluate:: it compiles the String as a method in the scope of aBehavior — a class or a metaclass,
whose instance variables, class variables and globals the source may name — and answers the
verified CompiledMethod with aSymbol (or nil) as its protocol and its source kept, installed
nowhere: Behavior >> addSelector:withMethod: installs it (§28.3), which is how the browser's save
(WS-E8.1) and PackageManager (WS-C8.1) change code. The method has exactly the layout manytalk
build gives a method of the corpus (the image's own binding objects as literals, the Rust verifier
of record re-verifying); syntax, scope and policy errors signal CompilationError with the
compiler's line:column: message, and inside a transaction the send is refused before effect with
TransactionEffectError (code modification, §28.3). Since slice WS-B6.3, with the bootstrap
fixpoint holding over the whole corpus (ADR-021 B.4), it compiles in the image: one method body,
Kernel-Compiler's MethodCompiler compile:in:classified: (the source parsed, compiled and verified
in the image under the class's package's temporaries policy, then assembled through
compiledMethodAssemble), so the browser's save compiles in the image at 0.1's release.
primCompile:in:classified: is its Rust twin, slice M7.0's primitive compilerCompile (mt-compiler
through mt-boot's live lowering), kept registered for the tests that compare the two; evaluate:
and warningsFor: keep the Rust path for doits (the owner's decision D37, question 13). modelFor: aString in: aBehavior (slice WS-B6.2) is the
in-image-only façade: the MethodModel the in-image compiler (Kernel-Compiler's MethodCompiler)
makes of a method source in the scope of aBehavior under its package's temporaries policy — a
value, with no effect on the image —, what the bootstrap fixpoint compares with the installed
methods (ADR-021 B.4); its errors are the in-image compiler's CompileErrors."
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

{ #category : #compiling }
Compiler class >> compile: aString in: aBehavior classified: aSymbol [
	"Compile aString as a method of aBehavior (a class or a metaclass), in its scope, and answer
	the verified CompiledMethod with aSymbol (or nil) as its category and its source kept —
	installed nowhere (Behavior >> addSelector:withMethod: installs it, §28.3; ADR-021 B.1).
	Compiled in the image by the in-image compiler (slice WS-B6.3, B.4's fixpoint holding).
	Syntax, scope and policy errors signal CompilationError with the compiler's line:column:
	message; refused before effect inside a transaction (code modification, §28.3)."
	^ MethodCompiler compile: aString in: aBehavior classified: aSymbol
]

{ #category : #compiling }
Compiler class >> primCompile: aString in: aBehavior classified: aSymbol [
	"compile:in:classified: on the Rust compiler (ADR-021 B.1, slice M7.0's primitive
	compilerCompile: mt-compiler through mt-boot's live lowering): the twin the tests compare the
	in-image compiler with — the same method, the same CompilationError texts, the same refusal
	inside a transaction."
	<primitive: #compilerCompile>
	^ CompilationError signal: 'cannot compile: ', aString printString
]

{ #category : #compiling }
Compiler class >> modelFor: aString in: aBehavior [
	"The MethodModel of the method aString compiled in the image in the scope of aBehavior (a
	class or a metaclass) under its package's temporaries policy, without any effect on the image
	(ADR-021 B.1; slice WS-B6.2): the in-image compiler's answer, which the bootstrap fixpoint
	compares with the installed method (B.4). A syntax, scope or policy error is the compiler's
	CompileError (ParseError, PolicyError) with its line:column: problem."
	^ MethodCompiler modelFor: aString in: aBehavior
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
