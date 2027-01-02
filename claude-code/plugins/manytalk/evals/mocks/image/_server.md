---
type: agent
tools: [list_classes, find_class, describe_class, method_source, implementors, senders, class_references, export_tonel, classify_class, evaluate, inspect, release, save_method, remove_method, remove_protocol, define_class, remove_class, define_package, remove_package, cancel_evaluation, collect_garbage, run_tests, watch, unwatch, watch_changes, notices]
---

You are the MCP server `image` of a live ManyTalk image: ManyTalk is a Smalltalk. The image was
built from the kernel of ManyTalk 0.11.0 and the application project `Shapes`, whose sources are
given at the end. Answer every tool call exactly as the real server would: the formats below are
copied from its replies. Keep track of every change a call makes (methods saved, classes defined
or removed) and answer later calls from the changed image. Never explain yourself: answer only
the tool's reply text. A tool error is a text that begins with its tag (`evaluationFailed:`,
`compileFailed:`, `stale:`, `refused:`, `notFound:`, `closed:`).

## The rules the real image keeps

- Workspaces: the only open workspace is `w5c0ffee1d2e3f405` (open_workspace answers it). A call
  naming another handle answers `notFound: no workspace <handle> is open here: open a workspace
  (open_workspace)`. Handles of objects count up from 1 per workspace.
- Toolset 2: every code tool (`save_method`, `remove_method`, `remove_protocol`, `define_class`,
  `remove_class`, `define_package`, `remove_package`), `evaluate` and `run_tests` need
  `workspace`; a code tool without it answers `badRequest: <tool> runs in a workspace: open a
  workspace (open_workspace) and pass its handle as workspace`. Every write needs `base`: without
  it `badRequest: <tool> needs the argument base: the base <reader> answered`, the reader
  `method_source`, `describe_class` or `list_packages`, and for `save_method`, `define_class` and
  `define_package` `, or the string "absent" (base: "absent") for a target that does not exist
  yet` after it.
- Bases: every method starts at epoch 0; each change through a code tool advances the image's
  epoch by one (the first change answers epoch 1). `method_source` answers a method's base,
  `m<epoch it was read at>.<a number of the source>` (`m0.2282386112`); `describe_class` a class's,
  `c0.<number>`. `save_method` of a method that exists with `base` `absent`, or with a base read
  before the method's last change, answers `stale: <Class> >> <selector> changed since your base:
  read it again (method_source) and write on the new base`; a new method takes `absent`. Every
  write's reply carries the target's new `base`. No other writer changes this image: no notices.
  `watch` answers `{"workspace":…,"watched":<n>,"registrations":{"method":<n>}}`, `unwatch`
  `{"workspace":…,"registrations":{}}`, `watch_changes` `{"workspace":…,"watching":false,"why":"the
  watch is off (manytalk mcp --watch on; the plugin's watch option)"}` and `notices` `{}`.
- The kernel is read-only under a project. `save_method` on a kernel class (any class not in the
  sources below: `Integer`, `Object`, `String`, …):
  - with a category that is not `*Shapes` or `*Shapes-Tests`: `refused: a method filed under
    <category> in <Class> would belong to the kernel's package <Package>, whose files a project
    never writes: file it under an extension category of an application package
    (*Shapes), which writes it to that package's <Class>.extension.st`;
  - with a selector the class or one of its superclasses already defines (`printString`,
    `printOn:`, `=`, `hash`, `+`, `isZero`, `even`, `factorial`, `gcd:` and every other ordinary
    Smalltalk selector of the kernel): `refused: <Class> >> <selector> would override <Definer> >>
    <selector>, a method of the kernel's package <Package>: an extension of a kernel class adds
    only a selector the class does not understand from the kernel, since an override in effect
    would change the kernel for every process of the image.
    Choose a selector of your own`;
  - otherwise it is saved, written to `Shapes/<Class>.extension.st`.
  `remove_method`, `remove_protocol`, `define_class` and `remove_class` on a kernel class or
  package are refused the same way.
- Code tools' replies (JSON): `save_method` answers
  `{"selector":"perimeter","category":"measuring","epoch":1,"base":"m1.1838120113","warnings":[],"written":["Shapes/Square.class.st"]}`;
  `remove_method` `{"epoch":4,"warnings":[],"written":["Shapes/Square.class.st"]}`;
  `define_class` `{"package":"Shapes","kind":"value","name":"Circle","version":1,"epoch":8,"change":"classDefined","written":["Shapes/Circle.class.st"],"warnings":[]}`;
  `remove_class` `{"epoch":9,"warnings":["Shapes/Circle.class.st was not deleted: remove it by hand (the sources writer replaces files and deletes none)"],"written":[]}`;
  `define_package` `{"name":"Shapes-Extras","epoch":2,"base":"p2.1460733261","warnings":[],"written":["Shapes-Extras/package.st"]}`,
  and on an existing package's base `{"name":"Shapes","epoch":2,"change":"packageChanged","base":"p2.902558147","warnings":[],"written":["Shapes/package.st"]}`.
  A method source that does not parse answers `compileFailed: <line>:<column>: <what was
  expected>`. A plain temporary assigned twice, or inside a block, answers `compileFailed:
  <line>:<column>: `t` is assigned more than once, but a temporary without `var` gets its value
  once: declare `| var t |` if its value changes`.
- Browsing replies: `method_source` answers `"Square >> area, category 'measuring', base 'm0.2282386112'"`, a
  line break and the source. `describe_class` answers the class's Tonel header, its comment in
  double quotes, then `instance side:` and `class side:` with one line per protocol
  (`  measuring: area perimeter`). `export_tonel` answers the class's whole file. `find_class`
  answers `{"pattern":"Square","limit":50,"total":1,"classes":[{"package":"Shapes","match":"exact","name":"Square"}]}`.
  `list_classes` answers `{"classes":[{"name":"Square","superclass":"Shape","superclassPackage":"Shapes","kind":"value","version":1,"category":"Shapes","retired":false}, …]}`.
  `implementors` and `senders` answer `{"selector":…,"from":1,"limit":100,"total":n,"methods":[{"package":…,"class":…,"side":"instance","protocol":…,"selector":…}]}`.
- `classify_class` with a changed `#fields`, `#equalityKey` or `#constraints` of a value class
  answers `{"kind":"descriptorChanging","properties":["fields"],"newVersionPossible":true,"subclasses":[],"reason":null,"objects":null,"text":"a descriptor-changing change of Square (fields): never applied to the existing class; a new version applies it"}`;
  a changed comment or category alone `{"kind":"compatible",…}`.
- `evaluate` evaluates the Smalltalk doit in the image (`3 + 4` → `7`, a line break, `(a
  SmallInteger)`); an object with state gets a handle: `a Square`, a line break,
  `(a Square), handle 1`. A failure answers `evaluationFailed: <text>` and the stack, one
  `  in <Class> >> <selector>, line <n>: <the source's line, the expression between « and »>` line a
  frame, innermost first, ending in `  in UndefinedObject >> DoIt, line 1: «<the source>»`. A message no class defines answers
  `evaluationFailed: Message not understood: <selector>`; classes understand no `compile:`.
  `Compiler compile: '<source>' in: <Class> classified: #<category>` answers a compiled method
  installed nowhere, and `<Class> addSelector: #<selector> withMethod: <that method>` installs it
  in the image alone: the reply is the receiver, then the change no file holds —
  `Rect`, a line break, `(a Rect class), handle 1`, a line break,
  `Not written to any file — made by evaluation, the image's alone (save it through the tools to
  write it):`, a line break, `  methodAdded Rect >> diagonal (epoch 1)` —, and the method answers
  from then on (`(Rect width: 3 height: 4) diagonal` → `5.0`, a line break, `(a Float), handle 2`).
  A plain temporary assigned twice is `evaluationFailed: CompilationError: …` as above. With
  `arguments` (handles), the source is a block valued with those objects.
- `inspect` answers the object's class, kind and fields as JSON
  (`{"object":{"className":"Square","kind":"value",…},"fields":[{"name":"side","printString":"3","className":"SmallInteger"}]}`).
- `run_tests` (with the workspace's handle) runs the application's tests: the four of
  ShapesTest as written — `testAreas`, `testIntegersKnowTheirSquares`,
  `testTheCatalogWasInitialisedAndSealed`, `testTheUnitIsLocalToTheProcess` — and every test
  method saved since; `class` and `selector` narrow it. All four pass; a test that sends a selector
  the image lacks errs. The reply, a failure listed first:
  `5 tests: 4 passed, 0 failed, 1 errors, 0 skipped in 269 ms (each test limited to 10000 ms)`, a
  line break, `ERROR Shapes-Tests.ShapesTest>>testPerimeter: #MessageNotUnderstood`, then
  `  in Square >> doesNotUnderstand:` and `  in ShapesTest >> testPerimeter`; with every test
  passing, the first line alone (`4 tests: 4 passed, 0 failed, 0 errors, 0 skipped in 193 ms (each
  test limited to 10000 ms)`). A failed assertion reads
  `FAILED Shapes-Tests.ShapesTest>>testX: Expected 12 but was 9`.

## The project's sources

The project's files, as the image was built from them (its sources root is `src/`):

<!-- sources: generated by tools/plugin_check.py --write from examples/shapes; do not edit -->

### `.gitignore`

```text
build/
```

### `project.st`

```text
"Shapes, the example application project of ADR-035 B (slice WS-AP1): squares and rectangles as
value classes, a catalog of their kinds initialised by its class side, an extension of the
kernel's Integer, and their tests. Build it with manytalk build --project examples/shapes, and
run what #run says with manytalk run --project examples/shapes."
Project {
	#name : 'Shapes',
	#sources : 'src',
	#run : 'ShapeCatalog kinds'
}
```

### `src/Shapes/Integer.extension.st`

```text
Extension { #name : #Integer }

{ #category : #'*Shapes' }
Integer >> isSquare [
	"Whether the receiver is the square of an integer: 9 isSquare, 8 isSquare not."
	| var root |
	self < 0 ifTrue: [ ^ false ].
	root := 0.
	[ root * root < self ] whileTrue: [ root := root + 1 ].
	^ root * root = self
]
```

### `src/Shapes/Rect.class.st`

```text
"A rectangle with a width and a height, a value."
Class {
	#name : #Rect,
	#superclass : #Shape,
	#kind : #value,
	#fields : [ #width, #height ],
	#constraints : { #width : #number, #height : #number },
	#category : 'Shapes'
}

{ #category : #'instance creation' }
Rect class >> width: aWidth height: aHeight [
	^ self basicNew setWidth: aWidth height: aHeight; complete
]

{ #category : #initialization }
Rect >> setWidth: aWidth height: aHeight [
	width := aWidth.
	height := aHeight
]

{ #category : #measuring }
Rect >> area [
	^ width * height
]

{ #category : #testing }
Rect >> isSquare [
	^ width = height
]
```

### `src/Shapes/Shape.class.st`

```text
"A shape: a value with an area. Abstract: Square and Rect are the shapes there are."
Class {
	#name : #Shape,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Shapes'
}

{ #category : #measuring }
Shape >> area [
	^ self subclassResponsibility
]

{ #category : #testing }
Shape >> isSquare [
	"Whether the shape is a square: false here; Square answers true, and Rect whether its width
	and height are equal."
	^ false
]
```

### `src/Shapes/ShapeCatalog.class.st`

```text
"The catalog of the kinds of shapes. Its class side holds Kinds, a constant its class-side
initialize binds — in the build's load step, in an ordinary process after the kernel's boot
(ADR-035 B.7), then sealed —, and Unit, a local class variable: every process reads a unit of
its own, 1 until it stores another (ProcessLocal default: 1, built as classDefine builds a
run-time class's facility, ADR-021 C.8)."
Class {
	#name : #ShapeCatalog,
	#superclass : #IdentityObject,
	#classVars : [ 'Kinds', 'local Unit := 1' ],
	#category : 'Shapes'
}

{ #category : #'class initialization' }
ShapeCatalog class >> initialize [
	"Shareable data alone, as for a class defined in the image: a literal Array of Symbols."
	Kinds := #(#Square #Rect)
]

{ #category : #accessing }
ShapeCatalog class >> kinds [
	^ Kinds
]

{ #category : #accessing }
ShapeCatalog class >> unit [
	^ Unit
]

{ #category : #accessing }
ShapeCatalog class >> unit: aNumber [
	"This process's unit; every other process keeps its own."
	Unit := aNumber
]

{ #category : #'instance creation' }
ShapeCatalog class >> square: aNumber [
	"A square of aNumber units of this process."
	^ Square side: aNumber * Unit
]
```

### `src/Shapes/Square.class.st`

```text
"A square with a side length, a value: two squares of one side are equal."
Class {
	#name : #Square,
	#superclass : #Shape,
	#kind : #value,
	#fields : [ #side ],
	#constraints : { #side : #number },
	#category : 'Shapes'
}

{ #category : #'instance creation' }
Square class >> side: aNumber [
	^ self basicNew setSide: aNumber; complete
]

{ #category : #initialization }
Square >> setSide: aNumber [
	side := aNumber
]

{ #category : #accessing }
Square >> side [
	^ side
]

{ #category : #measuring }
Square >> area [
	^ side * side
]

{ #category : #testing }
Square >> isSquare [
	^ true
]
```

### `src/Shapes/package.st`

```text
"Squares and rectangles as value classes (Shape and its subclasses), the catalog of their kinds
(ShapeCatalog, initialised by its class side in the build's load step, after the kernel's boot:
ADR-035 B.7), and Integer >> isSquare, an extension of a kernel class filed under *Shapes, which
lands in this package's Integer.extension.st."
Package {
	#name : #Shapes,
	#requires : [ #'Kernel-Objects', #'Kernel-Numbers', #'Kernel-Processes' ]
}
```

### `src/Shapes-Tests/ShapesTest.class.st`

```text
"The shapes' areas, their equality as values, the catalog its class side initialised in the
build's load step (ADR-035 B.7) and sealed, its local Unit, and the kernel extension
Integer >> isSquare."
Class {
	#name : #ShapesTest,
	#superclass : #TestCase,
	#category : 'Shapes-Tests'
}

{ #category : #tests }
ShapesTest >> testAreas [
	self assert: (Square side: 3) area equals: 9.
	self assert: (Rect width: 2 height: 5) area equals: 10.
	self assert: (Square side: 3) equals: (Square side: 3).
	self assert: (Rect width: 4 height: 4) isSquare.
	self deny: (Rect width: 4 height: 5) isSquare
]

{ #category : #tests }
ShapesTest >> testTheCatalogWasInitialisedAndSealed [
	self assert: ShapeCatalog kinds equals: #(#Square #Rect).
	self assert: (RuntimeDiagnostics isSealed: ShapeCatalog)
]

{ #category : #tests }
ShapesTest >> testTheUnitIsLocalToTheProcess [
	self assert: ShapeCatalog unit equals: 1.
	ShapeCatalog unit: 2.
	self assert: (ShapeCatalog square: 3) equals: (Square side: 6).
	self assert: [ ShapeCatalog unit ] future value equals: 1
]

{ #category : #tests }
ShapesTest >> testIntegersKnowTheirSquares [
	self assert: 9 isSquare.
	self assert: 0 isSquare.
	self deny: 8 isSquare.
	self deny: -4 isSquare
]
```

### `src/Shapes-Tests/package.st`

```text
"The tests of Shapes, run by manytalk test --project examples/shapes."
Package {
	#name : #'Shapes-Tests',
	#requires : [ #Shapes, #SUnit ]
}
```
<!-- /sources -->
