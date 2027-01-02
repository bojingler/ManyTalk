"The in-image compiler (ADR-021 B.1; spec §28.3, ADR-004, ADR-012, ADR-009 phase 3): Kernel-Compiler
mirrors the Rust compiler — the crates mt-syntax, mt-compiler and mt-bytecode — class by class, so
that the image compiles a method's source into a MethodModel, assembles it through
compiledMethodAssemble (B.2) and is proven equal to the Rust compiler at the bootstrap fixpoint
(manytalk verify --fixpoint, B.4). The Rust compiler stays the boot's phase 1 and the oracle (B.3,
D37 question 14); this package is the mechanism the browser's save and the new-version workflow use
(C.2, C.5) and the acceptance test of D2.

Slice WS-B6.1 built the front end: Scanner (the tokens of mt_syntax::lexer, with NumberParts for the
numeric literals and Token for a materialised token), Parser (mt_syntax::parser: methods and doits
into a ProgramNode tree — MethodNode, DoItNode, SequenceNode, ReturnNode, AssignmentNode, SendNode,
CascadeNode, BlockNode, LiteralNode, LiteralArrayNode, BraceArrayNode, VariableNode, TemporaryNode,
PragmaNode), PolicyRules (the ManyTalk policy of ADR-004 on top of the permissive grammar, with
CompileError, ParseError and PolicyError as its errors), the models of the back end's interface as
values (MethodModel, BlockModel, ManifestModel, TempDecl, PragmaModel, PrimitiveModel,
BindingReference, with Bytecodes as the opcode table their printer decodes) and
ClassDefinitionReader (the Tonel class header as a ClassDefinition value, with VariableDeclaration,
EscapeSchemaDefinition and ExportProjectionDefinition). Slice WS-B6.2 built the back end:
ScopeAnalyser (the class context, mt_compiler::scope), BindingRules with BindingReport (ADR-012 §2,
mt_compiler::bindings), CodeGenerator with CodeScope and ManifestBuilder (mt_compiler::codegen and
its capture manifests), BytecodeVerifier with VerifyError (mt_bytecode::verifier), BoundaryRules
with BoundaryWarning (mt_compiler::boundaries) and the façade MethodCompiler (modelFor:in:policy:,
compile:in:classified: through the assembly primitive compiledMethodAssemble, warningsFor:in:), and
Recompiler's per-package fixpoint (fixpointReportFor:, serially; manytalk verify --fixpoint
--package); the reflection primitives' façades are on CompiledMethod and CompiledBlock
(Kernel-Closures). Slice WS-B6.3 completed it: Recompiler fixpointReport takes the fixpoint over the
whole corpus, package by package, each package's methods compiled in parallel as the callbacks of
one plain parallelCollect: over { class. selector. source } triples that answer values (B.5) and
compared serially (manytalk verify --fixpoint [--parallel]); the class-side forms local, dynamic and
once are desugared as mt-compiler desugars them (F.1: ScopeAnalyser reads each name's form from the
declarations record through Class >> classSideDeclarations, CodeGenerator emits the facilities'
value and value: sends); ClassDefinitionReader reads WS-B7.1's declaration grammar with tonel.rs's
refusals and positions; and Compiler compile:in:classified:, the browser's save, runs on
MethodCompiler. Slice WS-B8.1 (ADR-022 J row 3) adds the capture-plan literal: the plan argument of
an under: form written as a literal array of Symbols compiles, here as in mt-compiler, to the
CapturePlan its standard form CapturePlan snapshotting: answers, built once and held in the literal
frame, which Recompiler compares field by field. SourcePositions with PositionedGenerator answers where
in its source an activation is (§28.1; Context >> sourceRange). The package is kernel code (ADR-009 P8): pure or
immutable-read methods, values for what crosses a boundary, the one assembly primitive a reflective
modification refused inside a transaction; its tests are Kernel-Compiler-Tests."
Package { #name : #'Kernel-Compiler', #requires : [ #'Kernel-Exceptions', #'Kernel-Text' ] }
