# ADR-012: Immutable temporaries by default, `var` cells, and conversion on import

Status: Accepted (the administrator's approval 2026-10-17: "please incorporate ADR-012 as
suggested"; the two sub-choices left to the administrator — the marker `var` and the syntactic
single-assignment rule — were taken as suggested); implemented 2026-10-17 by the compiler stream
WS-B3 (see "Implementation notes (WS-B3)": a sixth error kind, `AssignmentInExpression`, and the
treatment of captured bindings in re-executed inlined blocks were added there)
Date: 2026-10-17
Spec: §6.8.3 (capture manifests), §6.8.4 (enforced immutable-binding form: "Ordinary assignable
Smalltalk temporaries remain mutable cells unless such a form or an equivalent enforced rule
applies"), §6.8.6 (capture plans), §6.9.3–6.9.4 (safe callables, invocation-private cells),
§28.1 (reflection on activations)
Supersedes: the deferred options of ADR-004 (decision queue item 1)

## Context

§6.8.4 requires an enforced immutable-binding form and lets the corpus choose how far it
reaches: temporaries are mutable cells "unless such a form or an equivalent enforced rule
applies". ADR-004 enforced immutability for method and block arguments (the ANSI rule) and
introduced the binding block `[:x | ...] value: expr` as the immutable local, deferring any
convenience (`let x := expr.`, `x ::= expr`, `<immutable: #(x)>`) to the administrator after M1.

M2 showed the cost of the conservative default. Every temporary assigned once and then
captured by a spawned block or a safe callable is a mutable cell under that default, so the
capture needs a snapshot plan although nothing ever rewrites the cell. Measured on 2026-10-17:

| Corpus temporaries (965 in 468 methods) | Count |
|---|---|
| assigned exactly once, at method level | 793 (82 %) |
| assigned once inside a block (a real cell) | 58 (6 %) |
| assigned two or more times (accumulators, loop variables) | 114 (12 %) |

Capture-plan clauses: 51 `futureSnapshotting:`, 39 `asSafeCallableSnapshotting:`, 5 others,
against 265 plain `future`, `Task execute:` and `asSafeCallable` sites; nearly all clauses name
temporaries assigned once. The same heuristic over the Pharo 12 sources (39,070 temporaries in
21,030 methods): 83 % assigned once at method level, 4 % once inside a block, 12 % two or more
times, 1 % never assigned in the text. There is no legacy code to protect (D9), and every later
milestone adds more concurrent code, so the default is inverted now, between M2 and M3.

## Decision

### 1. Temporaries are immutable bindings by default

Three declaration forms, for method and block temporaries alike; arguments are unchanged
(already immutable):

| Form | Meaning |
|---|---|
| `\| x \|` | an **assign-once binding**: exactly one assignment, then immutable (the enforced rule of §6.8.4) |
| `\| x := expr \|` | an **initialised binding**: `x` bound to `expr` before the first statement |
| `\| var y \|` | a **mutable lexical cell**: today's semantics, assignable anywhere, including from nested blocks |

The forms combine inside one bar: `| count := 0  var total  item |`. `var` is a contextual
marker valid only inside a temporaries bar; it stays an ordinary identifier elsewhere.

### 2. The enforced rule (syntactic, version one)

A plain temporary `x` must satisfy, per declaring scope (method body or block body):

1. **Exactly one assignment statement** `x := expr` in the scope, and none inside any block
   nested in the scope, inlined or not (`ifTrue:`, `whileTrue:`, `to:do:`, `value:` bodies
   included). Two assignments → `ReassignedBinding` ("declare `| var x |`"); an assignment
   inside a nested block → `AssignmentInsideBlock` (same fix).
2. **Assignment before use**: the assignment statement textually precedes every read of `x`
   and every block, inlined or not, that references `x` → otherwise `UseBeforeAssignment` /
   `CaptureBeforeAssignment`. A capture before the assignment would copy `nil` silently; the
   classic shared-cell behaviour of such code needs `var`.
3. **No unassigned bindings**: a plain temporary with no assignment is `UnassignedBinding`
   (declare `var` to keep the classic `nil` cell, or initialise it).

The rule is purely syntactic and local to one method, so the Rust-hosted compiler, the
self-hosting compiler of M7 and the converter of §7 implement it identically, and the bootstrap
fixpoint (ADR-009) proves they agree. Flow-based definite assignment (both branches of an
inlined conditional assigning once) is deferred; such code declares `var` or restructures.

### 3. Desugaring (D6: standard Smalltalk first)

Every form is defined by its standard-syntax equivalent, the binding block of ADR-004:

- `| x | s1. x := e. rest` ≡ `s1. [:x | rest] value: e` (inlined; the binding has the same
  slot, non-local returns and the other temporaries behave as in the enclosing method);
- `| x := e | rest` ≡ `[:x | rest] value: e`;
- `| var y | ...` ≡ classic `| y | ...`.

A method written in Smalltalk-80 syntax keeps compiling unless it reassigns a temporary (or
assigns it from a nested block, or never assigns it); that is the one deliberate departure from
classic Smalltalk, and the converter of §7 makes it mechanical. The parser stays a superset:
the Pharo parse-only oracle of M0 is unaffected, the rule lives in scope analysis.

### 4. Manifests and capture plans

- An assign-once or initialised temporary enters the capture manifest as `#immutableBinding`:
  imported by copying its reference after boundary validation (§6.8.4), never imported when
  unused (F-34.3-035). This is observationally identical to a snapshot of a cell that is never
  rewritten after the capture, which rule 2 guarantees.
- A `var` cell stays `#mutableCell` and still needs a policy in a capture plan (F-34.3-036);
  the invocation-private cells of §6.9.4 (examples 10 and 11) therefore stay explicit.
- A snapshot plan that names an immutable binding is accepted (the copy it would make is the
  import anyway), so a migration can never break a build; the lint of §7 reports such entries
  as redundant. Naming a binding the block does not reference stays `UnknownName` (ADR-011
  D.1).

### 5. Reflection and layout

The compiled code's `TEMPS` table already records a kind per slot (`#argument`, `#temporary`,
`#binding`; ADR-005) and the runtime already refuses reflective stores into `#argument` and
`#binding` slots. Assign-once and initialised temporaries are recorded as `#binding`; `var`
cells as `#temporary`. No bytecode or layout version bump: `BYTECODE_VERSION` stays 2 (ADR-005
note). `thisContext tempNames` and `tempAt:` read every slot; `tempAt:put:` on a `#binding`
slot fails as for an argument.

### 6. Package policy for classic code

The Tonel package manifest gains `#temporaries`, default `#immutable`:

```
Package { #name : #'Legacy-Thing', #requires : [ ... ], #temporaries : #classic }
```

Under `#classic` every plain temporary is a mutable cell (today's rule); the `var` and
initialised forms stay accepted. The policy is per package, recorded by `manytalk inspect`, and
the compatibility bridge of ADR-009 Decision 3: a classic package loads unconverted and pays the
capture-plan boilerplate only where it crosses a concurrency boundary. Doits (`Compiler
evaluate:`, the workspace) compile under `#immutable`.

### 7. Conversion on import, and the corpus migration

`manytalk convert` rewrites Tonel sources method-locally with the compiler's own analysis:

- a temporary that violates rule 1–3 is marked `var`; a conforming temporary is left alone
  (optionally, `--initialised` folds a first-statement assignment into `| x := e |`);
- nothing else changes; the result compiles under `#immutable` with the behaviour it had under
  `#classic`, because `var` is exactly the classic cell and a conforming temporary is never
  written after its capture;
- `--to-classic` is the inverse (drops markers, expands initialisers) for export; the pair
  round-trips;
- deterministic, reversible, no whole-program analysis, so it applies to parcels (M10) as it
  does to the corpus;
- `manytalk lint` (name to be fixed by the stream) reports snapshot-plan entries that name an
  immutable binding.

What the converter cannot see is handled at run time: a reflective store into an immutable slot
fails loudly; a string compiled by `Compiler evaluate:` compiles under the current policy.

The corpus migration is the converter applied to `corpus/` followed by the lint-driven removal
of redundant plan clauses; every omission is a compile error with the fix in its message.

### 8. Verification

- Parser goldens for the three forms and the error kinds; scope-analysis tests for rules 1–3
  (including inlined control-flow bodies and nested blocks).
- The compiler property test over the Pharo sources: under `#classic` unchanged; under
  `#immutable` after `manytalk convert`, zero rejections, and bytecode identical to the classic
  compile except the `TEMPS` kinds and the manifest classification.
- `manytalk verify` on the migrated corpus; the capture rows F-34.3-034 to 038 and 041 re-run
  (036 declares its cell with `var`); the whole suite and both stage gates stay green.
- The bootstrap fixpoint of M7 covers the rule.

## Consequences

- About 80 of the 95 capture-plan clauses in the corpus disappear; about 170 declarations
  (18 %) gain `var`. For imported classic code, roughly one declaration in six gains a marker
  and the rest reads unchanged.
- Mutability becomes visible in the source, which is what D9 (precise effects) and the Level 0
  analyses of stages 7–8 want: a cell is declared, not inferred.
- One departure from classic Smalltalk, fully mechanical to bridge; recorded in
  `docs/use/compatibility-plan.md` (row 30).
- No image or bytecode version change; the compiler stream (parser, scope analysis, manifest
  classification, package policy, converter, lint) is medium-sized and disjoint from the
  parallel executor stream, so it runs in a worktree now and the corpus migrates at its merge.
- ADR-004's deferred options are closed: `let`, `::=` and `<immutable:>` are not adopted; the
  initialised binding `| x := expr |` is the convenience.

## Implementation sequence

1. **WS-B3 (compiler, worktree, now)**: `mt-syntax` (the three forms, `var` as a contextual
   marker, `#temporaries` in the package manifest), `mt-compiler` (rules 1–3 with the error
   kinds, `#binding` kinds, manifest classification, the policy), `mt-boot`/`manytalk`
   (`convert`, `lint`, `inspect` reporting the policy), tests, docs.
2. **Corpus migration (at the merge)**: `manytalk convert corpus --in-place`, remove the
   redundant plan clauses the lint reports, rebuild, verify, suites and gates green.
3. **Docs**: ADR-004 and ADR-005 amendments (this record), `docs/maintain/development.md` (the new
   commands), `docs/learn/getting-started.md` (the forms), class comments that mention capture plans,
   compatibility row 30, CHANGELOG, README status.

## Implementation notes (WS-B3, 2026-10-17)

Everything the record left to the stream, and what the implementation found.

- **Grammar** (`mt-syntax`, crate docs and `ast::Temporary`): `declaration = identifier | 'var'
  identifier | identifier ':=' primary`. `var` is a marker only when an identifier follows it
  inside the bar — `| var |` and `| var := 3 |` declare a temporary named `var`, `| var var |` a
  cell named `var`; outside a bar it is an ordinary identifier. The **initialiser is a primary**
  (a literal, a variable, a block, a brace array or a parenthesised expression), because the bar
  has no separators: `| count := 0  var total  item |` declares three temporaries, and
  `| x := self foo |` declares `x := self` and a temporary `foo` (whose `UnassignedBinding`
  message names that misparse and the fix `| x := (self foo) |`). An initialiser followed by
  anything but a declaration or the closing bar is a parse error with the same hint;
  `| var x := 1 |` is rejected (a cell takes no initialiser). The parser is the same under both
  policies; the AST records the form per declaration (`Plain`, `Var { marker }`,
  `Initialised { initialiser }`) with spans.
- **The rule** (`mt-compiler::bindings`): "assignment statement" is read literally — the whole
  expression of an expression statement of the declaring scope. An assignment elsewhere at the
  declaring level (`(x := e) foo`, `^ x := e`, the inner target of `a := x := e`, a brace-array
  element) is a sixth error kind, **`AssignmentInExpression`** (deviation: §2 names five kinds;
  this one says why such code needs `var`, and it keeps the desugaring of §3 exact). The six kinds
  are `PolicyRule` variants (`PolicyRule::BINDING_RULES`), reported as
  `CompileErrorKind::Policy(rule)` with a message naming the fix (`declare | var x |`); the
  compiler reports the first violation in source order once the rest of the method compiled, so
  duplicate, undeclared and the other policy errors come first. An initialised binding is a
  binding under both policies (its desugaring is a binding block): any assignment to it is
  `ReassignedBinding` or `AssignmentInsideBlock`, a read in its own or an earlier initialiser
  `UseBeforeAssignment`. A declared variable named by a primitive's `error:` keyword stays a cell
  (the primitive failure writes it). The value of a binding statement that ends a block or a
  doit is the bound value (`[:x | x] value: e`).
- **Code** (`codegen`, golden cases `ADR-012 …`): a binding statement is `<e> popBindTemporary n`
  (`pushTemporary n` follows in value position), initialisers run in declaration order at the
  start of their scope — in an inlined block after the nil reset of its other temporaries, so an
  initialiser reading a later-declared `var` cell sees `nil` on every iteration, as in a real
  block's fresh frame — and the nil reset of an inlined block's binding is `pushNil
  popBindTemporary n`. `TEMPS` kind `#binding`, manifest `#immutableBinding`; `var` cells
  `#temporary` / `#mutableCell`. No opcode was added; `BYTECODE_VERSION` stays 2 and no layout
  changed.
- **Captured bindings in loops** (left implicit by the record): an inlined block that runs more
  than once per activation of its real scope — a loop body or condition, or any inlined block
  inside one — would rebind its own bindings on every entry, so when a real closure captures one
  of them the inline form compiles as an ordinary send (`to:do:`, `whileTrue:`, `ifTrue:` …),
  extending the ADR-004 exclusions for loop variables and binding blocks; a captured binding is
  never rebound (§6.8.4) and each closure keeps the value of its own evaluation. The classic
  compile shares such a cell between evaluations, so the converter marks these temporaries `var`
  (reason *captured in a re-executed inlined block*), which keeps both behaviour and bytecode.
- **Runtime** (`mt-interp`, `Context >> tempAt:put:`): the primitive refused argument slots only;
  it now also refuses slots whose `TEMPS` kind is `#binding` (ImmutableError), which §5 and the
  ADR-005 note assumed. Tested by `ConformanceExecutionTest >> testReflectiveStoreIntoBindingIsRejected`.
- **Package policy**: `#temporaries : #immutable | #classic` in `package.st`
  (`TonelPackage::temporaries`, default `#immutable`; any other symbol is a read error), applied by
  the planner per package (an extension method follows the package that defines it). Doits —
  `Compiler evaluate:`, the workspace, `manytalk run --eval` — always compile under `#immutable`
  (open question 2 answered: no policy argument). The image does not record the policy (no
  layout change; package records in the image come with method editing), so **`manytalk inspect
  <corpus-dir>`** reports it per package (deviation: §6 says *inspect*; an image has no package
  table yet).
- **Converter** (`mt_compiler::convert`, `manytalk convert <dir> [--in-place | --out DIR]
  [--to-classic] [--initialised] [--verbose]`): textual edits from the span-carrying AST; marks
  `var` for every violation of §2 and for the loop-shared captures above. A **never-assigned
  temporary is marked `var`** (it keeps the classic `nil` cell; deleting unused ones would not
  round-trip). The output of every changed file is read back and re-analysed before anything is
  written; converting converted code changes nothing; `--to-classic` is the exact inverse without
  `--initialised` (with it, exact for one statement per line, otherwise equal up to whitespace).
  `--initialised` folds a scope's first binding statement into `| x := e |`, parenthesising a
  non-primary, unless `e` reads a temporary of the same bar. Package manifests are never edited
  (a `#classic` package gets a note). A temporary named `var` in classic code is the one
  ambiguity of the contextual marker (see the Pharo numbers): `| a var b |` now declares a cell
  `b`.
- **Lint** (open question 3): the command is **`manytalk lint <corpus-dir> [--fix]`**, the check
  **`redundant-snapshot`** (`mt_compiler::plans`). It plans the corpus as `build` does and decides
  by the block's compiled manifest, exactly as the runtime resolves the plan; it reports
  `file:line:column`, exits 1 on findings, and `--fix` rewrites: redundant names leave the literal
  array, and an empty plan becomes the plain message the corpus defines as the plan message with
  `#()` — `futureSnapshotting:` → `future`, `futureSnapshotting:transferTo:` →
  `futureTransferTo:`, `asSafeCallableSnapshotting:` → `asSafeCallable`,
  `execute:snapshotting:[transferTo:]` → `execute:[transferTo:]`, `on:snapshotting:` → `on:`;
  any other plan message keeps `#()`. Plans on blocks held in variables and free-standing
  `CapturePlan snapshotting:` are not checked.
- **Corpus migration**: `manytalk convert corpus --in-place` marked **188** temporaries `var` in 122
  methods of 49 files (168 assigned inside a block, 20 reassigned; no use or capture before
  assignment, no unassigned or loop-shared temporary), the Web packages included (47 markers,
  `Web-Server` and `Web-Tools`) because the corpus builds only converted; 924 plain temporaries
  stayed bindings. `manytalk lint corpus` then reported **80** redundant plan entries; **67** were
  removed by `--fix`, and **13** stay because their test is about the snapshot itself: the cells
  were declared `var` in F-34.3-036 (`counter`), 038 (`owned`, `ro`), 132 (`task`), 143 (`block`),
  146 (`owned`, `control`, `task`) and E-33.6-09 (`block`). Two tests asserted what the converter
  cannot see — `ContextReflectionTest >> testManifestNameAccessors` reflects on the manifest
  classification (`counter` is now `var`, and the test also checks a binding), and
  `ConformanceExecutionTest` compiled a classic doit string (now `| var t |`). Class comments and
  the narratives 09 and 11 describing removed plans were updated. Converting the migrated corpus
  changes nothing, the lint is clean, and `crates/mt-boot/tests/temporaries.rs` proves that every
  one of its 2 142 methods compiles under `#immutable` to the bytecode of its `--to-classic` form
  under `#classic` up to the reclassification — no behaviour changed, no loop was de-inlined.
- **Pharo 12 (§8)**: under `#classic` 138 076 methods parse, 89 255 compile (408 policy
  rejections, 48 413 undeclared — 9 of them a temporary named `var` before another temporary,
  which the contextual marker now reads as `var <name>`), 0 panics. All 89 255 were converted in
  memory and compiled under `#immutable`: **0 rejections, 0 bytecode differences** beyond the
  reclassification (`mt_compiler::convert::equivalent_modulo_bindings`); 4 458 methods changed.
  Of 35 975 plain temporaries **6 661 gained `var` (18.5 %)**: 4 495 assigned inside a block,
  1 363 reassigned, 741 assigned inside an expression, 23 captured and 4 read before their
  assignment, 21 never assigned (12 of them unused) and 14 captured in a re-executed inlined
  block; 29 314 stay bindings. The record's estimate of one in six holds (statement-only
  assignments cost the 741 expression cases).

- **Doit errors (integrator, at the merge)**: `compilerEvaluate` now signals `CompilationError`
  with the compiler's own message (`1:15: \`t\` is assigned more than once … declare \`| var t |\``)
  instead of failing into the body's generic `cannot compile:`, so the workspace shows the fix
  (`ConformanceExecutionTest >> testPlainTemporaryIsAnAssignOnceBinding` asserts it).

## Amendment (ADR-013, 2026-10-17)

Plans are passed with `under:` (ADR-013). The lint of §7 also covers `under:` arguments: in a
literal Symbol array or a `CapturePlan snapshotting:` with a literal array, it reports names that
denote immutable bindings (redundant) and names the manifest does not have (unknown).
Implemented by WS-C4 (ADR-013, "Implementation notes (WS-C4)"): `manytalk lint` runs the checks
`redundant-snapshot` (now also an empty literal plan, whose fix is the plain message),
`unknown-snapshot` (reported, never fixed) and `plan-selector`, whose `--fix` rewrites the
keyword-per-facet selectors of M2 and of the specification's illustrative style into the `under:`
forms (compatibility row 31); `mt_compiler::plans::plan_findings` computes all three with one
combined fix per message.

## Amendment (ADR-014, 2026-10-17)

The `var` marker extends to class headers (`#classVars : [ 'var Armed' ]`, `#classInstVars`, and
`classVariableNames: 'Count var Armed'` in the classic definition message): a class-side binding
without it is sealed after its class's initialisation. The package policy gains
`#classVariables : #classic`, and `manytalk convert` marks `var` on class-side variables assigned
outside the class-side `initialize`.

## Amendment (ADR-021: the rule in both compilers, `#classic` in the image, the converter, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: the bootstrap fixpoint (ADR-021 B.4) covers the assign-once
rule in both compilers, as §2 and §8 ask — `BindingRules` (`Kernel-Compiler`, WS-B6.2) implements
the three rules with the six error kinds and the package policies, and every corpus method
recompiled in the image equals the installed one, bytecode, temps and manifests included —; the
`#classic` temporaries policy is implemented in the image (one branch: every plain temporary a
cell), although the corpus has no `#classic` package; the converter of §7 stays `manytalk convert`
(`mt_compiler::convert`), Rust-hosted — nothing in-image is asked (B.6); and the open-questions
item below on `CompilationError`'s message is closed: the merge note built it, `compilerEvaluate`
signals the compiler's own message, and so does slice M7.0's `compilerCompile`.

*Declared in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):*
`mt_boot::compile_method_into_image` compiles under `#immutable`, the only policy the corpus uses;
the image carries no package policy until WS-B7.1 lowers the package records, so a `#classic`
package's methods would recompile differently until then — the corpus has none, and the round-trip
test holds for every method it compiles.

## Open questions

- Flow-based definite assignment (an inlined conditional assigning in both branches) — deferred
  until real code asks for it.
- Whether `Compiler evaluate:` should take a policy argument for classic snippets — answered
  no for now (doits are native); revisit with classic parcels (M10).
- Whether an assignment that *starts* its statement (`(x := e) foo`, `^ x := e`) should count as
  the binding statement: it has an exact desugaring (`[:x | x foo. rest] value: e`) and would
  spare 741 of the Pharo markers; kept out of version one for the simplest rule.
- `CompilationError` raised by `Compiler evaluate:` carries `cannot compile: <source>`, not the
  compiler's message: the `compilerEvaluate` primitive fails without passing the message on
  (mt-interp, the host's `compile_and_install`), so the workspace shows the generic text too; the
  message with its fix is visible in `manytalk build` and `manytalk run --eval`.

## Amendment (slice WS-FL: the cells of a round, 2026-12-31)

"Captured bindings in loops" above holds for a `var` cell now as for a binding: a closure that a loop's block
makes keeps the cell of its own round, under `#classic` as under `#immutable`. The block of the inline form stays a
closure then, and the form itself is no send any more (ADR-004's amendment of the same slice). So the classic
compile shares no cell between evaluations, and the converter's reason *captured in a re-executed inlined block* is
gone: such a temporary stays a binding if it keeps the rules of §2.
