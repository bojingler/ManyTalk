"Fixture of CodeGeneratorTest (ADR-021 B.1, B.4; slice WS-B6.2): the golden methods of
mt-compiler's tests/golden.rs as the corpus can hold them, compiled by manytalk build with the Rust
compiler and recompiled in the image by CodeGeneratorTest, which compares the two through the
reflection primitives. The class plays the harness's Point: instance variables x and y, the class
variable Registry (and Default from CodeGeneratorFixtureBase), the class-side instance variable
instanceCount — behind the sixteen runtime slots of a class object, so the class side's count reads
receiver variable 16 where the harness's synthetic class reads 0. The sources are the golden
sources but where the corpus differs from the harness: the package compiles under #immutable, so
the classic cases that reassign a temporary declare it var (the bytecode of a var cell is the
classic cell's); the fixture's own name replaces the global Point; the literals method leaves out
the two scaled decimals, which have no heap representation; the ADR-012 cases whose selectors
repeat earlier ones are renamed (sumSquaresTo:), and four are left out: the three whose binding a
closure captures in a re-executed inlined block (compiled as ordinary sends) and the one with an
initialised binding in an inlined block (reset on every entry) — the corpus is a fixed point of
manytalk convert, which would mark the first three var, and compiles under #immutable to the
bytecode of its classic form, which the fourth does not (crates/mt-boot/tests/temporaries.rs);
CodeGeneratorTest's golden leg reproduces all four —; the
primitive cases use the registered primitive basicAt and a neutral pragma. The literal plans of
ADR-022 J row 3 (slice WS-B8.1) are plans:with:, the golden case with a block in a variable for
its empty plan (manytalk lint reports an empty literal plan on a block literal as redundant), and
pairPlan, RecompilerTest's planted plan. Never instantiated; its methods are never sent."
Class {
	#name : #CodeGeneratorFixture,
	#superclass : #CodeGeneratorFixtureBase,
	#instVars : [ 'x', 'y' ],
	#classVars : [ 'var Registry' ],
	#classInstVars : [ 'var instanceCount' ],
	#category : 'Kernel-Compiler-Tests'
}

{ #category : #golden }
CodeGeneratorFixture class >> x: ax y: ay [
	^ self basicNew setX: ax y: ay
]

{ #category : #golden }
CodeGeneratorFixture class >> count [
	instanceCount := (instanceCount ifNil: [ 0 ]) + 1.
	^ instanceCount
]

{ #category : #golden }
CodeGeneratorFixture >> x [
	^ x
]

{ #category : #golden }
CodeGeneratorFixture >> empty [
]

{ #category : #golden }
CodeGeneratorFixture >> + aPoint [
	^ CodeGeneratorFixture x: x + aPoint x y: y + aPoint y
]

{ #category : #golden }
CodeGeneratorFixture >> setX: ax y: ay [
	| old |
	old := x.
	x := ax.
	y := ay.
	^ old
]

{ #category : #golden }
CodeGeneratorFixture >> chain [
	| a var b |
	a := b := 3.
	^ x := a
]

{ #category : #golden }
CodeGeneratorFixture >> literals [
	^ { 42. -7. 16rFF. 1e3. 3.14. 1.5e-3. 2r1.1e2. 'str''ing'. #sym. #at:put:. #+. #'with space'. $a. $ . #(1 $b 'c' #d #(e f) #[1 2] nil true false foo:bar: +). #[1 2 255]. nil. true. false }
]

{ #category : #golden }
CodeGeneratorFixture >> braces [
	^ { {}. { 1 }. { 1. 2. 3. 4. 5. 6 } }
]

{ #category : #golden }
CodeGeneratorFixture >> cascade [
	Transcript show: 'a'; cr; show: 'b'.
	^ self
]

{ #category : #golden }
CodeGeneratorFixture >> superCascade [
	super foo; bar: 1.
	^ self
]

{ #category : #golden }
CodeGeneratorFixture >> printOn: aStream [
	super printOn: aStream.
	aStream nextPutAll: ' point'
]

{ #category : #golden }
CodeGeneratorFixture >> sign [
	x > 0 ifTrue: [ ^ 1 ].
	x < 0 ifTrue: [ ^ -1 ].
	^ 0
]

{ #category : #golden }
CodeGeneratorFixture >> logic: a with: b [
	| var r |
	r := a ifTrue: [ 1 ] ifFalse: [ 2 ].
	r := a ifFalse: [ 3 ] ifTrue: [ 4 ].
	r := a ifFalse: [ 5 ].
	r := a and: [ b ].
	r := a or: [ b ].
	^ r
]

{ #category : #golden }
CodeGeneratorFixture >> diverge: a [
	a ifTrue: [ ^ 1 ] ifFalse: [ ^ 2 ]
]

{ #category : #golden }
CodeGeneratorFixture >> nested: a [
	^ a ifTrue: [ | t | t := 1. t ifNil: [ 2 ] ] ifFalse: [ 3 ]
]

{ #category : #golden }
CodeGeneratorFixture >> loops [
	| var i |
	i := 0.
	[ i < 10 ] whileTrue: [ i := i + 1 ].
	[ i = 0 ] whileFalse: [ i := i - 1 ].
	[ i := i + 1. i < 5 ] whileTrue.
	[ i := i - 1. i = 0 ] whileFalse.
	[ i := i + 1. i > 100 ifTrue: [ ^ i ] ] repeat
]

{ #category : #golden }
CodeGeneratorFixture >> sumTo: n [
	| var sum |
	sum := 0.
	1 to: n do: [ :i | sum := sum + i ].
	1 to: 10 do: [ :i | | t | t := i. sum := sum - t ].
	^ sum
]

{ #category : #golden }
CodeGeneratorFixture >> collectBlocks [
	| blocks |
	blocks := OrderedCollection new.
	1 to: 3 do: [ :i | blocks add: [ i ] ].
	^ blocks
]

{ #category : #golden }
CodeGeneratorFixture >> bindings [
	| var r |
	r := [ :a | a + 1 ] value: 2.
	r := [ :a :b | a + b ] value: r value: 3.
	r := [ :a :b :c | a + b + c ] value: 1 value: 2 value: 3.
	r := [ :a :b :c :d | a + b + c + d ] value: 1 value: 2 value: 3 value: 4.
	r := [ 42 ] value.
	r := [ :a :b | a - b ] valueWithArguments: #(10 3).
	^ r
]

{ #category : #golden }
CodeGeneratorFixture >> bindingInLoop [
	| blocks |
	blocks := OrderedCollection new.
	1 to: 3 do: [ :i | [ :j | blocks add: [ j ] ] value: i. [ :k | blocks add: k ] value: i ].
	^ blocks
]

{ #category : #golden }
CodeGeneratorFixture >> bindingCaptured [
	^ [ :input | [ CodeGeneratorFixture evaluate: input ] ] value: self computeInput
]

{ #category : #golden }
CodeGeneratorFixture >> notInlined: aBlock [
	| var r |
	r := aBlock value.
	r := x ifTrue: aBlock.
	r := aBlock whileTrue: [ 1 ].
	r := [ :a | a ] value.
	r := [ 1 ] value: 2.
	r := x ifTrue: [ :a | a ].
	r := [ :a | a ] valueWithArguments: { 1 }.
	^ r
]

{ #category : #golden }
CodeGeneratorFixture >> search: aCollection [
	| var found |
	found := nil.
	aCollection do: [ :each | each isNil ifFalse: [ aCollection do: [ :inner | inner = each ifTrue: [ found := inner. ^ found ] ] ] ].
	^ found
]

{ #category : #golden }
CodeGeneratorFixture >> context [
	^ thisContext
]

{ #category : #golden }
CodeGeneratorFixture >> contextInlined [
	^ true ifTrue: [ thisContext ] ifFalse: [ nil ]
]

{ #category : #golden }
CodeGeneratorFixture >> registry [
	Registry isNil ifTrue: [ Registry := Smalltalk new ].
	Default := Registry.
	^ Registry
]

{ #category : #golden }
CodeGeneratorFixture >> emptyBlock [
	^ [ ]
]

{ #category : #golden }
CodeGeneratorFixture >> adder [
	^ [ :a :b | | sum | sum := a + b. self note: sum. sum ]
]

{ #category : #golden }
CodeGeneratorFixture >> forever [
	[ self step ] repeat
]

{ #category : #golden }
CodeGeneratorFixture >> primitiveBasicAt: index [
	<primitive: #basicAt>
	^ self primitiveFailed
]

{ #category : #golden }
CodeGeneratorFixture >> primitiveAt: index [
	<primitive: #basicAt effect: #managedReadWrite error: ec>
	<goldenPragma: 'kept' with: 3>
	ec ifNotNil: [ ^ self error: ec ].
	^ nil
]

{ #category : #golden }
CodeGeneratorFixture >> count: n [
	| total := 0 var sum |
	sum := total.
	1 to: n do: [ :i | sum := sum + i ].
	^ sum
]

{ #category : #golden }
CodeGeneratorFixture >> adder: n [
	| k |
	k := n * 2.
	^ [ :a | a + k ]
]

{ #category : #golden }
CodeGeneratorFixture >> counter [
	| var n |
	n := 0.
	^ [ n := n + 1 ]
]

{ #category : #golden }
CodeGeneratorFixture >> last [
	^ [ :a | | t | t := a + 1 ]
]

{ #category : #golden }
CodeGeneratorFixture >> sumSquaresTo: n [
	| var sum |
	sum := 0.
	1 to: n do: [ :i | | t | t := i * i. sum := sum + t ].
	^ sum
]

{ #category : #golden }
CodeGeneratorFixture >> plans: r with: aBlock [
	| var total var count |
	total := 1.
	count := 2.
	Transcript fork: [ count ] under: #(count); fork: [ total ] under: #(total).
	^ { [ total ] futureUnder: #(total). Task execute: [ count ] transferTo: r under: #(count count). [ total + count ] futureUnder: #(total count). (Generator on: [ :y | y yield: total ] under: #(total)) capacity: 2. aBlock futureUnder: #(). #(total) size. [ 7 ] privateSpawnUnder: #() transferTo: nil on: nil controlled: false }
]

{ #category : #golden }
CodeGeneratorFixture >> pairPlan [
	| var total var count |
	total := 1.
	count := 2.
	^ [ total + count ] futureUnder: #(total count)
]
