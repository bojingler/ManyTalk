"I will generate bytecode version 2 from a ProgramNode tree (ADR-005; ADR-021 B.1), the mirror of
mt_compiler::codegen: push, store, popStore and popBindTemporary, send, superSend and sendSpecial
with the fourteen special selectors, jumps with the ext prefix, returns, createBlock, pop and dup
(Bytecodes); the inlining of the ifTrue:-family, the whileTrue:-family, to:do:, and:/or: and the
binding blocks of the value:-family and valueWithArguments:; the literal frame with BindingReferences
for globals and class variables (B.2); brace arrays as Array with: sends; the forms' desugaring of
F.1 (slice WS-B6.3, after WS-B7.1) — answering a MethodModel with its BlockModels, the interface
slice WS-B6.1 fixed. A skeleton in WS-B6.1; slice WS-B6.2 builds me, with CodeGeneratorTest over
MethodModels against literal expectations (ADR-021 J.3) and the per-package fixpoint."
Class {
	#name : #CodeGenerator,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}
