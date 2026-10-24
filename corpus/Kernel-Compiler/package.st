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
EscapeSchemaDefinition and ExportProjectionDefinition). Slice WS-B6.2 builds the back end:
ScopeAnalyser, BindingRules, ManifestBuilder, BoundaryRules, CodeGenerator, BytecodeVerifier and the
façade MethodCompiler, with the assembly and reflection primitives; slice WS-B6.3 the fixpoint:
Recompiler over parallelCollect: (B.5), the headers leg and the forms' desugaring (F.1). The package
is kernel code (ADR-009 P8): pure or immutable-read methods, values for what crosses a boundary; its
tests are Kernel-Compiler-Tests."
Package { #name : #'Kernel-Compiler', #requires : [ #'Kernel-Exceptions', #'Kernel-Text' ] }
