"I will resolve the names of a ProgramNode tree (ADR-021 B.1), the mirror of mt_compiler::scope
(ClassContext, GlobalNames, GlobalScope): a method's arguments and temporaries, the instance
variables of the class in layout order (Behavior >> allInstanceVariableNames), its class variables
with their forms (F.1: constants, var cells, and the local, dynamic and once facilities of §4.9.1,
read from the metaclass's declarations record), the globals of Smalltalk and the special names
self, super, thisContext, nil, true and false — the class context of a Behavior, instance or class
side. A skeleton in slice WS-B6.1, which fixed the tree I read (ProgramNode) and the interface I
feed (MethodModel); slice WS-B6.2 builds me with BindingRules, ManifestBuilder, CodeGenerator and
BytecodeVerifier behind the façade MethodCompiler."
Class {
	#name : #ScopeAnalyser,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}
