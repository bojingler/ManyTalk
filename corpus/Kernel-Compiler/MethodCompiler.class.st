"I will be the façade of the in-image compiler (ADR-021 B.1, B.2), the mirror of mt_compiler's
entry points: compile: aString in: aBehavior — parse (Parser), apply the policy (PolicyRules),
analyse (ScopeAnalyser, BindingRules), generate (CodeGenerator, ManifestBuilder), verify
(BytecodeVerifier) and assemble (MethodModel privateAssembleIn:, the primitive
compiledMethodAssemble) into a verified CompiledMethod that nothing installs (Behavior >>
addSelector:withMethod: installs, §28.3); modelFor: aString in: aBehavior policy: aSymbol — the
MethodModel without any effect, under the package's #temporaries policy, what the fixpoint compares
(B.4); warningsFor:in: — BoundaryRules' warnings. A CompileError of the front end or the back end
becomes a CompilationError with its line:column: message, the class Compiler compile:in:classified:
signals today. A skeleton in slice WS-B6.1; slice WS-B6.2 builds me, slice WS-B6.3 switches Compiler
compile:in:classified: to me once the fixpoint holds (D37 question 13: Compiler evaluate: stays on
the Rust path)."
Class {
	#name : #MethodCompiler,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}
