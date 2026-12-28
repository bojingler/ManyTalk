"The tests of the in-image compiler's front end (ADR-021 B.1, K; slice WS-B6.1), the mirror of
the Rust compiler's own tests: ScannerTest (mt-syntax's lexer tests: every token class on
fixtures, the numeric literals and their exact values, comments, positions, the lexical errors),
ParserTest (mt-syntax's parser tests: the trees on fixtures rendered in the compact prefix form,
the ADR-012 declaration forms, precedence, negative numbers, literals and literal arrays, blocks,
cascades, statements, assignments, brace arrays, comments, spans and errors), PolicyRulesTest
(mt-compiler's policy tests for the seven rules of ADR-004 on top of the permissive grammar, each
case rejected with the Rust compiler's rule, span and message), MethodModelTest (the models'
construction and the model's own printer against mt-bytecode's disassembler fixtures, the opcode
table), ClassDefinitionReaderTest (mt-syntax's Tonel header tests, headers only) and
CorpusParseTest, the two whole-corpus checks of ADR-021 K: every method of every class in the image
whose sourceCode is not nil parses — in package groups, so that each test stays within the parallel
executor's time limit and runs under MANYTALK_GC_STRESS, with a test that every package of the image
belongs to a group — and the header ToolSession definitionOf: renders for every class reads back into
a ClassDefinition whose names, kind and category match the class (the headers leg of B.4). Slice
WS-B6.2 added the back end's tests: ScopeAnalyserTest (scope.rs's contexts and the image's),
BindingRulesTest (every case of bindings.rs's tests under #immutable and #classic),
ManifestBuilderTest (semantics.rs's manifests, self references, non-local returns and slot kinds),
BoundaryRulesTest (boundaries.rs's cases and manytalk lint's fixture, the same texts at the same
places), CodeGeneratorTest (52 of golden.rs's 57 cases character for character — 56 since
WS-B6.3, all but the scaled decimals', and every one since WS-L1a2 —, the
semantics suite's generator cases, the work of the capture analysis counted by a
CodeGeneratorCounter, and CodeGeneratorFixture's methods — the golden methods as the
corpus holds them, on CodeGeneratorFixtureBase — recompiled and compared with the installed ones
through the reflection primitives), BytecodeVerifierTest (mt_bytecode's verifier fixtures, each
verdict also the verifier of record's through compiledMethodAssemble), MethodCompilerTest (the
compile and the assembly, their errors, the transaction refusal, modelFor:in: without effect) and
RecompilerTest (Kernel-Objects at 0 differences, planted differences in B.4's form). Slice WS-B6.3
added the class-side forms' cases — CodeGeneratorTest's four F.1 golden shortcuts and the port of
mt-compiler's tests/forms.rs, ScopeAnalyserTest's forms read from the declarations record —,
ClassDefinitionReaderTest's declaration grammar with tonel.rs's refusals and positions,
MethodCompilerTest's browser save compiled in the image, RecompilerTest's forms fixtures at the
fixpoint through parallelCollect:, the callbacks' values and the package groups, and the headers
leg's full equality in CorpusParseTest; the whole corpus's fixpoint is
crates/manytalk/tests/fixpoint.rs's ignored test and the release gate's step 2 (ADR-021 J.1).
DeepSourceTest compiles what nests thousands of levels deep, on every worker, and asks for the error
beyond the bound (ADR-004's amendment on nesting). EndlessLoopTest runs loops without an end that are
returned or assigned within a block. ManyArgumentsTest sends messages of thousands of arguments.
Kernel packages never require SUnit; this package does."
Package { #name : #'Kernel-Compiler-Tests', #requires : [ #SUnit, #'Kernel-Compiler' ] }
