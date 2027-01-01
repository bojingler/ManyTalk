# Source text

*Use. A page of [the language](../language.md). Learn it first: [1. The first expression](../../learn/01-the-first-expression.md).
Exact rules: [specification §1.11](../../../spec/foundation_specification.md).*

What can stand in a method or in the workspace: literals, arrays, blocks, names and pragmas, and what the compiler refuses.

## Literals

| You write | It is | |
|---|---|---|
| `42`, `-5`, `16rFF`, `2r101`, `1e3` | an `Integer` | as large as you like. The number before `r` is the base, 2 to 36. `1e3` is 1000 |
| `0.5`, `1.5e5`, `1e-3` | a `Float` | 64 bits |
| `1.5s2` | a `ScaledDecimal` | exact; the number behind `s` says how many digits it prints, at most 1000 |
| `$a`, `$ ` | a `Character` | `$ ` is the space |
| `'it''s'` | a `String` | a quote inside is written twice |
| `#size`, `#at:put:`, `#+`, `#'two words'` | a `Symbol` | |
| `#[1 2 255]` | a `ByteArray` | numbers from 0 to 255 |
| `#(1 $a name (2 3))` | a `LiteralArray` | literals alone: see [below](#arrays) |
| `nil`, `true`, `false` | the one object of its class | |

```smalltalk
{ 16rFF. 1e3. 1e-3. 1.5s2 * 3. 2 raisedTo: 70. 1 / 3 + (2 / 3) }
"=> #(255 1000 0.001 4.50s2 1180591620717411303424 1)"
```

`1 / 3` is no literal but a message. It answers a `Fraction`, which is exact.

**Every literal is a value.** It has no identity of its own: the same one written twice is the same object (`==`), and nothing can change
it. So it goes into every process as it is.

A comment stands in double quotes. A `-` right before a digit makes a negative number where a number can stand: `3 - -4` is 7, and
`#(3 -4)` has two elements. Behind a number it is the message: `3 -4` is -1.

## Text

A `String` doesn't change. Messages such as `,` and `copyReplaceAll:with:` answer a new one, and a `StringBuilder` puts a long one
together:

```smalltalk
| builder |
builder := StringBuilder new.
1 to: 3 do: [ :i | builder print: i; nextPutAll: ' ' ].
builder contents
"=> '1 2 3 '"
```

```smalltalk
'abc' at: 1 put: $x
"=> Message not understood: at:put:"
```

A `Symbol` is another kind of value than a `String`, and never equal to one. Ask for `asString` or `asSymbol`:

```smalltalk
{ 'abc' == ('ab' , 'c'). #abc = 'abc'. #abc = 'abc' asSymbol. $a = 'a' }
"=> #(true false true false)"
```

A character is one code point of Unicode, and `size` counts characters, not bytes.

## Arrays

In standard Smalltalk `#(1 2)` and `{ 1. 2 }` both make an `Array`. In ManyTalk they are two kinds of thing:

| | `#(1 2)` | `{ 1. 1 + 1 }` |
|---|---|---|
| Is | a value, written down: a `LiteralArray` | an object, made anew each time: an `Array` |
| Holds | literals. A name in it is a symbol, and nothing is computed: `#(1 + 1)` has three elements | the answers of any expressions, with full stops between them |
| `at:put:` | fails | stores |
| Goes to other processes | yes | not by itself: [lend it](../library/plans.md#lending), or send what `asReadOnlyCopy` answers |

**The two are never equal,** and no error says so. What `collect:`, `select:`, `,` and `sorted` answer is an `Array`, so compare it with
one:

```smalltalk
| doubled |
doubled := #(1 2) collect: [ :each | each * 2 ].
{ doubled = #(2 4). doubled = { 2. 4 }. doubled = #(2 4) asArray. doubled asLiteralArray = #(2 4) }
"=> #(false true true true)"
```

```smalltalk
#(1 2) at: 1 put: 9
"=> ImmutableError: write to a completed value or read-only object"
```

`asArray` answers an `Array` that you can change. `asLiteralArray` needs elements that could stand in a literal. `isArray` is true for
both kinds. [Array literals and Arrays](../../understand/programming-model/array-literals.md) says how to find such comparisons in
code that you bring along.

## Blocks

A block with up to four arguments is run with `value`, `value:`, `value:value:` and so on, one with more with `valueWithArguments:`. The
number has to fit:

```smalltalk
[ :a :b | a + b ] value: 1
"=> Error: This block accepts 2 argument(s), but was called with 1"
```

- An empty block answers `nil`.
- An argument keeps its value: nothing can be assigned to it.
- A `Symbol` can take the place of a block with one argument: `#(3 4) collect: #factorial`.
- `^` in a block ends the method in which the block is written. If that method has ended already, or if the block runs in another
  process, the error is `CannotReturn`.
- A block and its method share their variables in one process. What goes along into another one: [plans](../library/plans.md).

Some messages are not sent when their blocks stand in the code: [which ones](../language.md#messages-that-the-compiler-carries-out).

## What a name means

The compiler looks for a name in this order and takes the first that fits:

1. a temporary or an argument, from the innermost block outwards
2. an instance variable of the class; in a method of the class side, one of the [class side](class-side.md#a-variable-for-each-class)
3. a class variable of the class or of a superclass
4. a global: a class, or a name that a package or `Smalltalk at:put:` has made

So a temporary may hide an instance variable of the same name, and a class variable may hide a class. The compiler says nothing about
it. In one list a name stands only once, and a subclass can't declare a variable again that a superclass has.

If nothing fits, the source doesn't compile. No variable comes into being by itself:

```smalltalk
Semaphore new
"=> CompilationError: 1:1: undeclared variable Semaphore"
```

- A name begins with a letter or `_`, and goes on with letters, digits and `_`. Letters such as `é` are letters too.
- `self`, `super`, `thisContext`, `nil`, `true` and `false` are taken. `super` can only receive a message. `thisContext` is the method or
  block that is running, for tools; it allows more than the specification does ([known
  deviations](../../maintain/conformance.md#the-known-deviations-stage-10)).
- Names have no packages: a class has one name in the whole image. There are no shared pools. Classes that need the same constants take them
  from a common superclass, or ask one class for them.
- Nothing is private. Everybody can send every message. A protocol named `private` is a word to the reader.

## Pragmas

A pragma stands between the name of a method and its statements: `<name>` or `<name: literal>`. It does nothing by itself. Code that looks for
it can read it:

```smalltalk
Class {
	#name : #Report,
	#superclass : #IdentityObject,
	#category : 'Shop'
}
```

```smalltalk method Report
daily
	<menu: 'Today' order: 1>
	^ 'nothing sold'
```

```smalltalk
(Report compiledMethodAt: #daily) pragmas
"=> #(#menu:order: -> #('Today' 1))"
```

ManyTalk itself asks a method of yours for these:

| Pragma | Effect |
|---|---|
| `<runsAlone>` | `manytalk test --jobs` runs this test with no other beside it |
| `<expectsBoundaryRejection>` | the compiler doesn't warn of blocks in this method that take along what can't cross |

`<primitive: #name module: #Module>` is the kernel's way into the runtime. A number, as in classic systems, is refused.

## What the compiler refuses

It names the line and the column, and nothing runs. In the browser the text stands below the method. `manytalk build` puts the file
before it. Beside the rules for [temporaries](../language.md#temporaries) these are its own, where other Smalltalks often only warn:

```smalltalk
^ 3.
4
"=> CompilationError: 2:1: statement after ^ is unreachable: ^ ends the method; remove the statement or the ^"
```

```smalltalk
#(1 2) do: [ :each | each := 3 ]
"=> CompilationError: 1:22: cannot store into argument each: it keeps its value …"
```

```smalltalk
| all |
all := super.
all
"=> CompilationError: 2:8: super can only be the receiver of a message; write self for the object"
```

```smalltalk
{ 1. ^ 2 }
"=> CompilationError: 1:6: ^ cannot be an element of a brace array"
```

```smalltalk
| a a |
a := 3.
a
"=> CompilationError: 1:5: a is already declared in this scope"
```

```smalltalk
3 + 4 true
"=> CompilationError: 1:5: true is a literal, not a selector"
```

```smalltalk method Report
weekly
	<primitive: 60>
	^ 3
"=> 2:2: primitive 60 is numbered; ManyTalk primitives are named (<primitive: #name module: #Module>)"
```

What cannot be read at all has a message too: `')' expected to close parenthesis opened at line 1, column 1, found end of input`.

A **warning** stops nothing. There is one for a block that goes into another process and takes a `var` along, or `self` of a class whose
objects belong to one process. The program would fail there when it runs ([plans](../library/plans.md)).

## Limits

Code that people write comes near none of these. Programs that write code may.

| | At most |
|---|---|
| levels of anything nested in one source: parentheses, arrays, blocks, and messages sent to an answer one after another | 32,768 |
| blocks one in another | 4,096 |
| arguments and temporaries of a method together with those of the blocks merged into it, or of one block | 65,535 |
| literals of a method, or of one block | 65,535 |
| the code that `ifTrue:` or a loop jumps over | 65,535 bytes when compiled |
| variables of a method that its blocks use, counted in every block that uses them | 1,048,576 |
| the exponent of an integer: `1e10000` | 10,000 |

```smalltalk
1e10001
"=> CompilationError: 1:1: exponent too large (at most 10000 in an Integer)"
```
