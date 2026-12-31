# manytalk convert and manytalk lint

Both commands work on Tonel sources. `convert` changes declarations only; `lint` compiles the
sources as `build` does and reports what compiles but is wrong or redundant.

## manytalk convert

```text
manytalk convert <dir> [--in-place | --out <dir>] [--to-classic] [--initialised] [--verbose]
```

`<dir>` is a directory of packages (a project's sources root, `src`) or one package directory. A
project directory itself is refused ("is neither a package directory nor a corpus of packages").
The command reads every package with the compiler's own analysis and decides per declaration.

| Option | What it does |
|---|---|
| (none) | a dry run: lists the changed files and counts the markers; writes nothing |
| `--in-place` | rewrites the changed files |
| `--out <dir>`, `-o <dir>` | writes a converted copy of the packages, all their files, to the directory; not with `--in-place` |
| `--to-classic` | the inverse: removes the `var` markers (temporaries and class-side) and expands `\| x := e \|` into `\| x \| x := e.`, for export to a classic dialect |
| `--initialised`, `--initialized` | also folds a scope's first binding statement into `\| x := e \|`, parenthesising a message; not with `--to-classic` |
| `--verbose`, `-v` | lists every marker with its place and reason |

**What it marks.** A plain temporary gets `var` when it breaks the assign-once rule, for one of
these reasons (the `--verbose` wording):

| Reason | Classic code like |
|---|---|
| reassigned binding | `x := 1. x := x + 1.` |
| assignment inside block | `items do: [ :each \| sum := sum + each ]` |
| assignment in expression | `^ (x := 3) + 1` |
| use before assignment | `x printString. x := 3.` |
| capture before assignment | `b := [ x ]. x := 3.` |
| unassigned binding | `\| x \| ^ x` (it keeps the classic `nil` cell) |

A temporary that a block keeps from a round of a loop is not marked for that: each round has its own
(`manytalk:language`). A class
variable or class-side instance variable gets `var` when a method of its class, of a subclass or of
an extension of either assigns it outside a class-side `initialize` (for a class-side instance
variable, class-side methods only); every other one stays a constant, sealed after the class-side
`initialize`. Nothing else changes: not the superclass, not `package.st`, not a method body.

**Its guarantees.** The converted sources compile under the default policies with the behaviour
they had under `#classic`: `var` is exactly the classic cell, and a temporary left alone is never
written after its capture. Every changed file is read back and analysed again before anything is
written. Converting converted code changes nothing. Without `--initialised`, `--to-classic` gives
back the original text exactly. One ambiguity: a classic temporary named `var` followed by another
temporary (`| a var b |`) now reads as a marker, `b` a cell.

**Its output** (a dry run with `--verbose`):

```text
src/Legacy-Shop/Basket.class.st:6:17: var Default (class variable assigned outside the class-side initialize, in Basket class >> default at src/Legacy-Shop/Basket.class.st:24:21)
src/Legacy-Shop/Basket.class.st:6:39: var Created (class variable assigned outside the class-side initialize, in Basket class >> new at src/Legacy-Shop/Basket.class.st:18:2)
src/Legacy-Shop/Basket.class.st:44:4: var sum (assignment inside block)
src/Legacy-Shop/Basket.class.st:60:4: var best (assignment inside block)
10 methods read, 2 changed in 1 files
temporaries: 2 marked `var`, 4 left as assign-once bindings
  var: assignment inside block                  2
note: Legacy-Shop declare #temporaries : #classic; the converted sources also compile under #immutable — remove the key to adopt the default
class-side variables: 2 marked `var` (assigned outside the class-side initialize), 1 left constants (sealed after the boot phase)
note: Legacy-Shop declare #classVariables : #classic; the converted sources also run sealed — remove the key to adopt the default
dry run: nothing written (use --in-place or --out <dir>)
```

`--in-place` ends with `rewrote 1 file(s) in place`, `--out` with `wrote 2 file(s) to <dir>`.

**What it does not do**, and you do: move `Object` subclasses to the roots `IdentityObject` and `ValueObject`; turn a `var` class
variable into `once`, `local` or `dynamic` where that is what the code means (the converter only
ever writes `var`); replace lazy initialisation and class-side mutable objects; replace classic
protocol the kernel lacks; remove the `#classic` keys from `package.st`.

`--initialised` in action, a first statement folded:

```text
-	| net tax |
-	net := self total.
+	| net := (self total) tax |
```

It does not fold when the expression reads a temporary of the same bar.

## manytalk lint

```text
manytalk lint --project <dir> [--kernel <dir>] [--fix] [--loop-variables]
manytalk lint <corpus-dir> [--fix] [--loop-variables]
```

Under `--project` the kernel's corpus (the release's, or `--kernel`) and the project's sources
root compile together as `manytalk build --project` compiles them, and only the application's
packages are reported and fixed. Findings print as `file:line:column: <check>: <message>` (the
comment checks as `file:line`), then a summary line; the exit status is 1 while findings remain.

| Check | Reports | `--fix` |
|---|---|---|
| `redundant-snapshot` | a literal plan naming an immutable binding (`futureUnder: #(amount)` where `amount` is `\| amount \|`), or an empty literal plan | removes the name; an empty plan becomes the plain message (`futureUnder: #()` → `future`) |
| `unknown-snapshot` | a plan name the block does not capture: `InvalidCapture` at run time | none |
| `plan-selector` | a selector with the plan in it: `futureSnapshotting:`, `execute:snapshotting:transferTo:`, `on:snapshotting:capacity:`, `fork:borrowing:`, `parallelCollect:allocatingFrom:named:` and their kin | rewrites into the `under:` form |
| `boundary-capture` | a block literal sent to a boundary operation (`future`, `Task execute:`, `fork:`, `parallelCollect:` …) that captures `self` of an identity class (directly or through an instance variable) or a `var` cell no literal plan names | none: bind the values first, or name the cell in the plan |
| `missing-class-comment`, `missing-package-comment` | a class file or `package.st` without its comment | none |
| `code-modification-primitive` | a `<primitive:>` declaration of a code-modification primitive outside the kernel's own classes | none |

`--loop-variables` adds notes, which are no findings and leave the exit status alone: `loop-variable` names each
`var` declared in the block of a loop that a block captures and that all rounds shared before 0.12. If that
block outlives its round, the program answers otherwise now; declare the variable before the loop to share it.

The rewrites of `--fix`: `futureSnapshotting: n` → `future` when every name is a binding, else
`futureUnder: n`; `futureSnapshotting: n transferTo: r` → `futureTransferTo: r under: n`;
`on: b snapshotting: n capacity: c` → `(on: b under: n) capacity: c`; `fork: b borrowing: { q }
allocating: { a }` → `fork: b under: q , a`; `parallelDo: b borrowingDisjoint: r` →
`parallelDo: b under: (BorrowRequest exclusiveEach: r)`. Unknown names and rewrites that would
reorder effects stay for you: `--fix` ends with `N finding(s) remain for a rewrite by hand`.

A run over a class with three classic plans and no comment, before `--fix`:

```text
./src/Legacy-Shop/Pricer.class.st:12:39: redundant-snapshot: futureSnapshotting: names the immutable binding amount; write future
./src/Legacy-Shop/Pricer.class.st:12:19: plan-selector: futureSnapshotting: puts the plan in the selector, not in one under: argument; write future
./src/Legacy-Shop/Pricer.class.st:20:18: plan-selector: futureSnapshotting: puts the plan in the selector, not in one under: argument; write futureUnder: #(count)
./src/Legacy-Shop/Pricer.class.st:25:4: boundary-capture: Pricer >> rateLater: the block of #future captures self (through rate); a Pricer owned by a process or an actor cannot cross the boundary (BoundaryViolation at run time): bind the values the block needs to temporaries before it, or make Pricer an actor and send it requests (inside a turn, capture Actor current rather than self)
./src/Legacy-Shop/Pricer.class.st:1: missing-class-comment: the class Pricer has no class comment; write what it is for in double quotes before `Class {`
17 methods checked: 1 redundant snapshot plan, 0 plans with unknown names, 2 keyword-per-facet plan selectors, 1 boundary capture, 1 missing class comment, 0 missing package comments, 0 code-modification primitive declarations
```

`--fix` turned `[ amount * 2 ] futureSnapshotting: #(amount)` (a binding) into `[ amount * 2 ]
future`, and `[ count * 2 ] futureSnapshotting: #(count)` (a `var` cell) into `[ count * 2 ]
futureUnder: #(count)`; the comment and the capture of `self` were fixed by hand.

The `boundary-capture` finding is the warning `manytalk build` prints too; it is never fatal to
the build, but the code fails at run time. Fix it as `manytalk:concurrency` shows:

```smalltalk
"Before: captures self through the instance variable rate."
Pricer >> rateLater [
	^ [ rate * 2 ] future
]

"After: the block captures a binding to a number."
Pricer >> rateLater [
	| current |
	current := rate.
	^ [ current * 2 ] future
]
```
