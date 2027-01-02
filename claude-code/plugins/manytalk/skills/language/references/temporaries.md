# Temporaries and captures in detail

The rule of `manytalk:language` section 2, every refusal with its fix, and what a block takes into
another process. Every example here runs as shown (a doit compiles as a method body does).

## The three forms and their standard Smalltalk

| Form | What it is | Desugars to |
|---|---|---|
| `\| x \| … x := e. rest` | assign-once binding | `… [ :x \| rest ] value: e` |
| `\| x := e \| rest` | initialised binding | `[ :x \| rest ] value: e` |
| `\| var y \| …` | mutable cell | the classic `\| y \| …` |

The binding block is the standard-Smalltalk immutable local: its parameter cannot be assigned. The
compiler inlines it, so the binding has an ordinary slot, `^` returns from the method, and the
other temporaries are the method's. Initialisers run in declaration order before the first
statement; an initialiser may read an earlier binding of the same bar, never its own name or a
later one.

`var` is a marker only inside a temporaries bar and only before a name: `| var |` declares a
temporary called `var`, `| var var |` a cell called `var`. Everywhere else `var` is an ordinary
identifier.

## The rule, read literally

For a plain `| x |`, in the method or block body that declares it:

- **One assignment statement.** The whole expression of one statement of that body is `x := e`.
  An assignment anywhere else is refused: in a nested block, inlined or not (the bodies of
  `ifTrue:`, `and:`, `whileTrue:`, `to:do:`, `do:` count), or inside an expression (`(x := e) foo`,
  `^ x := e`, the inner target of `a := x := e`, an element of a brace array).
- **Before use.** That statement precedes every read of `x` and every block that mentions `x`,
  even one that only reads it later. A block made before the assignment would capture `nil`.
- **Assigned at all.** A plain temporary nobody assigns is refused; a classic `nil` cell is
  declared `var`.

The rule is syntactic and local to the method: there is no flow analysis, so assigning a plain
temporary in both branches of an `ifTrue:ifFalse:` is refused. Bind the conditional's value
instead, `x := cond ifTrue: [ a ] ifFalse: [ b ].`, or declare `var`.

An initialised binding `| x := e |` is a binding too: any assignment to it is refused as a second
one.

## Every refusal and its fix

Reassigned (the fix is a cell):

```smalltalk refused
| total |
total := 0.
total := total + 5.
total
"=> `total` is assigned more than once"
```

Assigned inside a block, the classic accumulator:

```smalltalk refused
| sum |
sum := 0.
#(1 2 3) do: [ :each | sum := sum + each ].
sum
"=> `sum` is assigned inside a block"
```

```smalltalk run
| var sum |
sum := 0.
#(1 2 3) do: [ :each | sum := sum + each ].
sum
"=> 6"
```

Often a cell is not needed at all: `#(1 2 3) inject: 0 into: [ :a :b | a + b ]` binds nothing.

Assigned inside an expression:

```smalltalk refused
| x |
^ (x := 3) + 1
"=> `x` is assigned inside an expression"
```

```smalltalk run
| x |
x := 3.
x + 1
"=> 4"
```

Read before its assignment, and captured before its assignment:

```smalltalk refused
| x |
x printString.
x := 3.
x
"=> `x` is read before its assignment statement"
```

```smalltalk refused
| x b |
b := [ x ].
x := 3.
b value
"=> a block references `x` before its assignment statement and would capture nil"
```

Move the assignment up; if the code really shares a cell with the block, declare `| var x |`.

Never assigned:

```smalltalk refused
| best |
best
"=> `best` is never assigned"
```

The initialiser is a primary. A keyword or unary message is read as the end of the initialiser,
the rest as more temporaries; a binary operator is a parse error. Both messages show the fix:

```smalltalk refused
| n := self size |
n
"=> write `| x := (self size) |`"
```

```smalltalk refused
| n := 3 + 4 |
n
"=> an initialiser is a literal, a variable, a block or a parenthesised expression"
```

```smalltalk run
| n := (3 + 4) |
n
"=> 7"
```

A cell takes no initialiser, and an argument is never assigned:

```smalltalk refused
| var n := 0 |
n
"=> a 'var' cell takes no initialiser"
```

```smalltalk refused
[ :x | x := 3 ] value: 1
"=> it keeps its value; use a temporary of your own"
```

The compiler reports the first violation of a method, after its other errors (undeclared names,
syntax). `save_method`, `define_class` and `evaluate` answer the same message (`evaluate` and
`define_class` with its `line:column`); `manytalk build` prefixes it with `file:line:column`.

## Loops and blocks

A block's own temporaries are fresh at each evaluation of the block, inlined loop bodies included,
so a temporary declared inside the loop body is assign-once there:

```smalltalk run
| var sum |
sum := 0.
1 to: 3 do: [ :i | | square | square := i * i. sum := sum + square ].
sum
"=> 14"
```

A closure made in a loop keeps the variables of its own iteration, whichever loop it is and whatever they
are: the loop variable, a binding, a `var` cell. To share a cell between iterations, declare it before the
loop.

```smalltalk run
| blocks |
blocks := OrderedCollection new.
1 to: 3 do: [ :i | | double | double := i * 2. blocks add: [ double ] ].
(blocks collect: [ :each | each value ]) asArray
"=> #(2 4 6)"
```

Until 0.11 an inlined loop shared a captured `var` cell between its iterations. An image built then keeps that
for its methods and for every method saved in it, since it compiles them with its own compiler; evaluations
(`run --eval`, a workspace, `Compiler evaluate:`) go through the binary's compiler and have a cell for each
iteration. `manytalk build` ends the difference. `manytalk lint --loop-variables` lists the cells concerned.

Inlined messages are not sent: the `ifTrue:` and `ifNil:` families, `and:`, `or:`, the `while` forms,
`repeat`, `to:do:`, the `value` family of a literal block, and `to:by:do:` with a literal step other than 0.
A class's own method of such a name is not asked at a literal site; a loop asks its start for `<=` (`>=` for a
negative step) and `+`. Give the method another name, or pass the block in a variable, which always sends.

## Reflection

A context shows its variables and changes none, binding or `var`: `thisContext tempAt:put:` fails for both.

```smalltalk refused
| x |
x := 3.
thisContext tempAt: 1 put: 4.
x
"=> InvalidContextOperation"
```

Once its method or block has returned, a context shows nothing more: `receiver`, `tempAt:` and `sender` signal the same error.

## Captures: one process, another process

In one process, closures share lexical cells as in every Smalltalk:

```smalltalk run
| var count bump |
count := 0.
bump := [ count := count + 1 ].
bump value; value.
count
"=> 2"
```

A block that runs in another process (`future`, `Task execute:`, `Generator on:`,
`asSafeCallable`, a task scope's `fork:`, `parallelCollect:` and the other boundary operations)
runs in a fresh environment built from its capture manifest, the list of what its code uses:

| What the block uses | What the child gets |
|---|---|
| a binding: `\| x \|`, `\| x := e \|`, an argument | a copy of the reference, checked at the boundary |
| `self`, or an instance variable (which reads `self`) | the same: a binding to the receiver |
| a `var` cell named in the `under:` plan | a private cell initialised from the parent's |
| a `var` cell not named in the plan | nothing: `InvalidCapture` before the child exists |
| a global or a class variable | the shared binding itself (class-side state is sealed or a form) |

A binding is not an immutable value: copying the reference does not copy the object, so the object
must be allowed to cross, which a process-owned identity object is not:

```smalltalk refused
| list |
list := OrderedCollection new.
[ list size ] future value
"=> it captures list (an OrderedCollection)"
```

What may cross: numbers, Characters, Strings, Symbols, completed values, read-only literals,
classes, shared references, actor references, safe callables. To hand data over, compute a value
first (`list size`, `list asArray asReadOnlyCopy`) and capture that binding.

The snapshot plan, its standard form and its shorthand answer the same plan:

```smalltalk run
| var total |
total := 5.
([ total * 2 ] futureUnder: (CapturePlan snapshotting: #(total))) value
"=> 10"
```

```smalltalk run
| var total |
total := 5.
([ total * 2 ] futureUnder: #(total)) value
"=> 10"
```

A name the block does not capture is refused at run time (`InvalidCapture`), and the compiler
warns about a `var` cell no literal plan names, in `manytalk build`, `manytalk run --eval` and
`evaluate`'s warnings, before anything runs. The compiler also warns when a boundary block
captures `self` of an identity class. Naming a binding in a plan is accepted and changes nothing;
`manytalk lint` reports it as redundant and `--fix` removes it.
