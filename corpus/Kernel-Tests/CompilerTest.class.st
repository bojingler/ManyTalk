"Compiler compile:in:classified: (ADR-021 B.1, slice M7.0), the method twin of evaluate: — on the
primitive compilerCompile until slice WS-B6.3, on the in-image MethodCompiler since (the Rust twin
is primCompile:in:classified:, which Kernel-Compiler-Tests' MethodCompilerTest compares it with): a
method's source compiled in a class's scope answers a
CompiledMethod that is installed nowhere, with the selector, class, category, arity and source
the request gave it; a class-side method compiles in the metaclass's scope; a syntax error, an
undeclared name, a source that is not a String or a scope that is not a class or a metaclass
signals CompilationError; and inside a transaction the send is refused before effect with
TransactionEffectError (code modification, §28.3). The bytecode's equality with the method
manytalk build installed is the Rust round-trip test of crates/manytalk/tests/compile.rs."
Class {
	#name : #CompilerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
CompilerTest >> testCompilesAMethodWithoutInstallingIt [
	| source installed method |
	installed := OrderedCollection >> #addLast:.
	source := installed sourceCode.
	method := Compiler compile: source in: OrderedCollection classified: #adding.
	self assert: #addLast: equals: method selector.
	self assert: OrderedCollection == method methodClass.
	self assert: #adding equals: method category.
	self assert: 1 equals: method numArgs.
	self assert: source equals: method sourceCode.
	self deny: installed == method.
	self assert: installed == (OrderedCollection >> #addLast:)
]

{ #category : #tests }
CompilerTest >> testCompilesAClassSideMethodInTheMetaclassScope [
	| method |
	method := Compiler compile: 'answerSeven ^ 3 + 4' in: CompilerTest class classified: nil.
	self assert: #answerSeven equals: method selector.
	self assert: CompilerTest class == method methodClass.
	self assert: method category isNil.
	self assert: 0 equals: method numArgs.
	self deny: (CompilerTest class includesSelector: #answerSeven)
]

{ #category : #tests }
CompilerTest >> testCompileErrorsSignalCompilationError [
	self should: [ Compiler compile: 'broken ^ ' in: Object classified: #broken ] raise: CompilationError.
	self should: [ Compiler compile: 'broken ^ undeclaredName' in: Object classified: #broken ] raise: CompilationError.
	self should: [ Compiler compile: 42 in: Object classified: #broken ] raise: CompilationError.
	self should: [ Compiler compile: 'fine ^ 1' in: 42 classified: #broken ] raise: CompilationError
]

{ #category : #tests }
CompilerTest >> testCompileIsRefusedInsideATransaction [
	self
		should: [ Transaction atomic: [ Compiler compile: 'fine ^ 1' in: Object classified: #fine ] ]
		raise: TransactionEffectError
]
