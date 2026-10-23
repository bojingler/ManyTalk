"I will run the bootstrap fixpoint (ADR-021 B.4, B.5; D2): for every class of the image and every
method whose sourceCode is not nil, MethodCompiler modelFor:in:policy: as the callbacks of one plain
parallelCollect: over the { class. selector. source } triples (each callback reads values and the
class object and answers a MethodModel, a value), then, serially, the comparison with the installed
method slot by slot — the header, the bytecodes, the temps' kinds, the literal frame (Floats by IEEE
bit pattern, classes and bindings by identity, CompiledBlocks recursively with their manifests), the
pragmas —, the verifier's verdict, the boundary warnings and the headers leg (ClassDefinitionReader
over ToolSession definitionOf:), reported one line per difference with both disassemblies
(methodDisassemble and the model's own printer) and the summary fixpoint: N methods, M blocks, 0
differences; manytalk verify --fixpoint runs fixpointReport. A skeleton in slice WS-B6.1; slice
WS-B6.2 builds the per-package fixpoint, slice WS-B6.3 the whole corpus with parallelCollect:."
Class {
	#name : #Recompiler,
	#superclass : #IdentityObject,
	#category : 'Kernel-Compiler'
}
