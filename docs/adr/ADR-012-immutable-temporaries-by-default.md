# ADR-012: Immutable temporaries by default, `var` cells, and conversion on import

Status: Accepted (owner approval 2026-10-17: "please incorporate ADR-012 as suggested"; the two
sub-choices left to the owner — the marker `var` and the syntactic single-assignment rule — were
taken as suggested and remain overturnable until the compiler stream lands)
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
convenience (`let x := expr.`, `x ::= expr`, `<immutable: #(x)>`) to the owner after M1.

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
  `docs/compatibility-plan.md` (row 30).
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
3. **Docs**: ADR-004 and ADR-005 amendments (this record), `docs/development.md` (the new
   commands), `docs/getting-started.md` (the forms), class comments that mention capture plans,
   compatibility row 30, CHANGELOG, README status.

## Amendment (ADR-013, 2026-10-17)

Plans are passed with `under:` (ADR-013). The lint of §7 also covers `under:` arguments: in a
literal Symbol array or a `CapturePlan snapshotting:` with a literal array, it reports names that
denote immutable bindings (redundant) and names the manifest does not have (unknown).

## Amendment (ADR-014, 2026-10-17)

The `var` marker extends to class headers (`#classVars : [ 'var Armed' ]`, `#classInstVars`, and
`classVariableNames: 'Count var Armed'` in the classic definition message): a class-side binding
without it is sealed after its class's initialisation. The package policy gains
`#classVariables : #classic`, and `manytalk convert` marks `var` on class-side variables assigned
outside the class-side `initialize`.

## Open questions

- Flow-based definite assignment (an inlined conditional assigning in both branches) — deferred
  until real code asks for it.
- Whether `Compiler evaluate:` should take a policy argument for classic snippets (default: no;
  the workspace is native).
- The lint's name and whether it should rewrite as well as report.
