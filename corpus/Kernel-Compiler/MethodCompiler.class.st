"I am the façade of the in-image compiler (ADR-021 B.1, B.2), the mirror of mt_compiler's entry
points. modelFor: aString in: aBehavior policy: aSymbol parses the method source (Parser), resolves
its names in the class context (ScopeAnalyser), analyses its temporaries (BindingRules), generates the
code with its manifests (CodeGenerator, ManifestBuilder) under the temporaries policy #immutable or
#classic, verifies it (BytecodeVerifier) and answers the MethodModel — a value, without any effect
on the image: what the bootstrap fixpoint compares with the installed method (Recompiler, B.4).
modelFor:in: takes the policy of the class's package (ScopeAnalyser temporariesPolicyOf:, #immutable
until WS-B7.1's records). compile: aString in: aBehavior classified: aSymbol assembles the model into
a verified CompiledMethod through compiledMethodAssemble (MethodModel privateAssembleIn:source:
category:, the Rust verifier re-verifying, B.2) with the source and the category, installed
nowhere — Behavior >> addSelector:withMethod: installs (§28.3). warningsFor:in: answers
BoundaryRules' warnings as `line:column: message` Strings over the image's declared boundary
operations — since slice WS-K7 over the declarations of the selectors the method sends alone
(BoundaryRules tableFromImageFor:), the table the browser's save shares. doitModelFor:in:policy:
compiles a doit as the Rust compile_doit does (a #DoIt method
answering its last statement), for the golden tests; doits themselves stay on the Rust path (D37,
question 13).

Errors: modelFor: signals the front end's and the back end's CompileErrors as they are (ParseError,
PolicyError, and the generator's #undeclaredVariable, #duplicateVariable, #invalidPragma, #limit,
#unsupportedLiteral and #verifier), each with its line:column: problem; compile:in:classified:
translates them into the CompilationError the class Compiler signals today, keeping the text, and
lets the assembly's CompilationError (an undeclared binding, the verifier of record) and its
TransactionEffectError (code modification inside a transaction) through. Built by slice WS-B6.2;
since slice WS-B6.3, the whole-corpus fixpoint holding, Compiler compile:in:classified: — the
browser's save — is compile:in:classified: (its Rust twin is Compiler primCompile:in:classified:),
and the class-side forms of ADR-021 F.1 compile through their facilities as mt-compiler compiles
them."
Class {
	#name : #MethodCompiler,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}

{ #category : #compiling }
MethodCompiler class >> nodeAndModelFor: aString in: aBehavior policy: aSymbol [
	"{ the MethodNode. the MethodModel } of a method source in the scope of aBehavior under the
	temporaries policy; CompileErrors as the compiler reports them."
	| node |
	node := Parser parseMethod: aString.
	^ Array with: node with: (CodeGenerator compile: node in: aBehavior policy: aSymbol)
]

{ #category : #compiling }
MethodCompiler class >> modelFor: aString in: aBehavior policy: aSymbol [
	"The MethodModel of a method source in the scope of aBehavior (a class or a metaclass) under
	the temporaries policy #immutable or #classic — parsed, analysed, generated and verified in the
	image, with no effect on it (mt_compiler::compile_method_source_with)."
	^ (self nodeAndModelFor: aString in: aBehavior policy: aSymbol) at: 2
]

{ #category : #compiling }
MethodCompiler class >> modelFor: aString in: aBehavior [
	"The model under the policy of aBehavior's package (ADR-012 §6)."
	^ self modelFor: aString in: aBehavior policy: (ScopeAnalyser temporariesPolicyOf: aBehavior)
]

{ #category : #compiling }
MethodCompiler class >> doitModelFor: aString in: aBehavior policy: aSymbol [
	"The MethodModel (selector #DoIt) of an expression sequence compiled in the scope of
	aBehavior, answering the value of its last statement (mt_compiler::compile_doit_source_with)."
	^ CodeGenerator compileDoIt: (Parser parseDoIt: aString) in: aBehavior policy: aSymbol
]

{ #category : #compiling }
MethodCompiler class >> compile: aString in: aBehavior classified: aSymbolOrNil [
	"A verified CompiledMethod of aBehavior compiled from aString in the image and assembled
	through compiledMethodAssemble (ADR-021 B.2) with aString as its source and aSymbolOrNil as its
	category, installed nowhere. Syntax, scope and policy errors signal CompilationError with the
	compiler's line:column: message, a source that is not a String or a scope that is not a class
	or a metaclass CompilationError as Compiler's primitive fallback words it; code modification,
	refused before effect inside a transaction and in a write-once rule (§4.9.5) — before compiling, as the Rust path's effect gate
	refuses even a source that does not compile. ADR-019 H.1."
	| model epoch |
	Transaction restrictsEffects ifTrue: [
		^ TransactionEffectError signal: '#compile:in:classified: inside a transaction or the initialization rule of a write-once binding: code is not changed there (§28.3), so nothing was compiled; compile it afterwards' ].
	(aString isString and: [ aString isSymbol not and: [ Behavior isClass: aBehavior ] ])
		ifFalse: [ ^ CompilationError signal: 'cannot compile: ' , aString printString ].
	epoch := RuntimeDiagnostics layoutEpoch.
	model := [ self modelFor: aString in: aBehavior ] on: CompileError do: [ :error |
		^ CompilationError signal: (self compilationErrorTextOf: error source: aString in: aBehavior) ].
	"The model names instance variables by their numbers: where these have changed before it is assembled, it is compiled again."
	^ (model privateAssembleIn: aBehavior source: aString category: aSymbolOrNil since: epoch)
		ifNil: [ self compile: aString in: aBehavior classified: aSymbolOrNil ]
]

{ #category : #compiling }
MethodCompiler class >> compilationErrorTextOf: aCompileError source: aString in: aBehavior [
	"The text of the CompilationError Compiler compile:in:classified: signals for the same source:
	the compiler's line:column: problem — but for a scaled decimal the lowering cannot build (one
	written with a radix or with a scale above 1000), which the Rust path refuses in the lowering after its
	compiler, naming the method instead of a position (live::LiveError::Lower)."
	aCompileError kind == #unsupportedLiteral ifFalse: [ ^ aCompileError messageText ].
	^ (ScopeAnalyser for: aBehavior) methodClassName asString , '>>' , (Parser parseMethod: aString) selector asString , ': ' , aCompileError problem
]

{ #category : #compiling }
MethodCompiler class >> compile: aString in: aBehavior [
	"compile:in:classified: with no category (nil)."
	^ self compile: aString in: aBehavior classified: nil
]

{ #category : #checking }
MethodCompiler class >> warningsFor: aString in: aBehavior [
	"The boundary-capture warnings of the method aString compiled in the scope of aBehavior, as
	Strings `line:column: message` (BoundaryRules over the image's declared operations); empty
	when there are none or the source does not compile. Since slice WS-K7 the declarations are read
	for the selectors the method sends alone (BoundaryRules tableFromImageFor: of its
	selectorsSentIn:) — the same warnings, the analysis asking its table for the method's own sends
	only —, where tableFromImage read every method of the image: 0.13 s in a release build, minutes
	under a debug build's collector stress. A source without a block literal draws no warning and is
	not compiled. The browser's save answers these warnings (ToolSession >> methodWarningsFor:in:)."
	| policy nodeAndModel node |
	(aString isString and: [ (aString includes: $[) not ]) ifTrue: [ ^ Array new: 0 ].
	policy := ScopeAnalyser temporariesPolicyOf: aBehavior.
	nodeAndModel := [ self nodeAndModelFor: aString in: aBehavior policy: policy ] on: CompileError do: [ :error | ^ Array new: 0 ].
	node := nodeAndModel at: 1.
	^ BoundaryWarning
		textsOf: (BoundaryRules warningsOf: node model: (nodeAndModel at: 2) scope: (ScopeAnalyser for: aBehavior) table: (BoundaryRules tableFromImageFor: (BoundaryRules selectorsSentIn: node)))
		in: aString
]
