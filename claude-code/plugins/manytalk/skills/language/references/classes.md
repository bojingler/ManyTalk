# Value classes, identity classes, header changes

Detail for `manytalk:language` sections 1, 4 and 7. Several doits below define a class through
`PackageManager`, the path `define_class` takes, only to show what the image does; in a project
make such changes with `define_class` and `save_method`.

## Choosing the root

| The object | Root | Header |
|---|---|---|
| has state that changes, a resource, a connection, a builder, a cursor | `IdentityObject` | `#instVars : [ 'items' ]` |
| is immutable after construction and compared by its contents | `ValueObject` | `#kind : #value`, `#fields : [ … ]` |
| is the abstract superclass of value classes | `ValueObject` | `#kind : #abstract` |
| has class-side methods only, pure computation (an encoder, a façade) | `ValueObject` | `#kind : #abstract` |
| has class-side methods only, with effects or mutating their arguments | `IdentityObject` | — |

The kernel follows the same rule: `Association`, `Interval`, `String`, `Symbol` and the numbers are
values; `OrderedCollection`, `Dictionary`, `StringBuilder` and the streams are identity objects. A
value may refer to identity objects in its fields; such a field compares by the referent's
identity, never its contents.

## Identity classes

Header keys: `#name`, `#superclass`, `#instVars`, `#classVars`, `#classInstVars`, `#category`, and
`#type : #variable` or `#type : #variableByte` for indexed instances. A missing `#kind` means
identity. `new` is `self basicNew initialize`; `copy` is `self shallowCopy postCopy`, so a class
that owns a collection overrides `postCopy` to copy it. An object of region 0 (made while the image
booted) or of a shared region, which other processes may write, is copied inside `Transaction
atomic:`: `postCopy` may run again and must change only the copy, and an effect such as I/O there
fails with `TransactionEffectError`. `deepCopy` copies every object of a region it reaches, into
the region where the caller allocates, and reads the whole graph inside one `Transaction atomic:`
once it reaches such an object, so a class's own `deepCopyInto:` may run inside that transaction
(I/O and actor requests there are refused). `=` is identity unless the class
defines `=` and `hash` (both, consistently), which an identity class may: collections compare by
contents that way. An identity object belongs to the process or actor that made it; another process
reaches it only through the constructs of `manytalk:concurrency`.

## Value classes

Header keys beyond the identity ones: `#kind : #value`; `#fields : [ #a, #b ]`, the representation
in order, without the inherited ones, which come first; `#equalityKey : [ #a ]`, the fields that
compare, own or inherited (default: all, and `export_tonel` leaves the default out); `#constraints :
{ #a : #number }` with the vocabulary `#number`, `#integer`, `#text` (a String, not a Symbol),
`#value` and `#identity`. A value class has no `#instVars`; `define_class` refuses them ("a value
class declares #fields, not #instVars").

**Construction.** A factory on the class side gets construction storage with `basicNew`, fills the
fields in an instance-side method with ordinary assignments, and sends `complete`:

```smalltalk
Money class >> amount: aNumber currency: aString [
	^ self basicNew setAmount: aNumber currency: aString; complete
]
```

`complete` validates the declared fields, the constraints and the references, and answers the
frozen value; on failure it signals `ValueConstructionError` and no partial value escapes. A
factory may check more before `basicNew` (`step isZero ifTrue: [ ^ self error: … ]`), but only
the constraints are enforced by the runtime. `fromFields:` builds a value from an Array of its
fields in declaration order:

```smalltalk run
(Association fromFields: #(1 2)) printString
"=> '1 -> 2'"
```

```smalltalk refused
Interval from: $a to: $c
"=> ValueConstructionError"
```

`Interval` declares its fields `#number`; Characters fail the constraint at completion.

**What a value class may not define.** `=` and `hash` are the runtime's, `==`, `~~`, `~=` and
`identityHash` are so in every class, and `new` is `shouldNotImplement` (a value is never seen half-built). A method of a protected selector
is refused before effect, the whole definition with it:

```smalltalk refused
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Money, #superclass : #ValueObject, #kind : #value, ',
        '#fields : [ #amount, #currency ], #category : ''Sketch'' }'
    comment: 'An amount of a currency.'
    newVersion: false
    methods: { { #instance. '= other ^ amount = other amount'. 'comparing' } })
"=> ProtectedSemanticsError: #'=' is a protected semantic operation of a value class"
```

```smalltalk refused
Association new
"=> This message is not appropriate for this object"
```

To compare by fewer fields, declare `#equalityKey`; for another comparison, give it another
selector (`sameAmountAs:`, `<`). Values equal under a partial key are `=` with equal hashes, but
not `==`, because `==` compares the whole representation:

```smalltalk run
| tagged a b |
tagged := ValueClass named: #Tagged fields: #(key note) equalityKey: #(key).
a := tagged fromFields: #(1 #first).
b := tagged fromFields: #(1 #second).
{ a = b. a == b. a hash = b hash }
"=> #(true false true)"
```

**Equality domains.** Every class declaration is a domain of its own: values of two declarations
are never equal, even with the same name and fields. A value and an identity object are never `=`
or `==`. The numbers form the one domain that spans classes (`1 = 1.0`, but `1 == 1.0` is false).

```smalltalk run
| first second |
first := ValueClass named: #Point2 fields: #(x) equalityKey: #(x).
second := ValueClass named: #Point2 fields: #(x) equalityKey: #(x).
(first fromFields: #(1)) = (second fromFields: #(1))
"=> false"
```

**After completion** a value is immutable: its setters, `instVarAt:put:` and every other write fail
with `ImmutableError`. `copy` answers the value itself. A value with an identity object in a field
does not make that object immutable or shareable.

## The classifier

`classify_class` takes a proposed header (and the class it edits) and answers, changing nothing,
`{ kind, properties, text, newVersionPossible, subclasses, reason, objects, changes }`:

| Property changed | Kind |
|---|---|
| nothing (the header reads as the class is) | `noChange` |
| the comment, the category | `ordinary` |
| a class variable added, with its form | `ordinary` |
| the package, when both packages have the same policies | `ordinary` |
| a class variable removed, or its form or rule changed | `descriptorChanging` |
| any class-side instance variable | `descriptorChanging` |
| instance variables of an identity class added anywhere, removed, reordered, or renamed with `renamed` | `layoutChanging` |
| instance variables of which one goes and another comes, without `renamed` | `refused`, `changes.open` true: say whether they are one |
| `#type`; instance variables of an exception class with an escape schema, or above one | `descriptorChanging` |
| an instance variable that a class above or below has already | `refused` |
| a value's `#fields`, `#equalityKey`, `#constraints` | `descriptorChanging` |
| `#kind`, the superclass | `descriptorChanging` |
| the package, to one with other policies | `descriptorChanging` |
| the name | `refused`: define the new class and remove the old |
| `Object` as the superclass | `refused` |
| a class of the kernel's packages, beyond its comment and category | `refused` |

`define_class` with the header of an existing class applies an `ordinary` change in place (reply
`classChanged`) and keeps the class, its instances, methods and class-side state. It refuses a
`descriptorChanging` change unless `newVersion` is true, with the classifier's text: "a
descriptor-changing change of Square (fields, equalityKey): never applied to the existing class
(§28.6.1); a new version applies it (§28.6.2)". An in-place change given without a comment keeps
the class's comment.

`reason` (null where there is none) says why the instances that exist can't take the variables, and
what to do instead. `objects`, for other instance variables, is about how many instances there are
(garbage may be counted): the dry run counts them in a short stop. `changes` says what becomes of each
variable:

| `changes` | Says |
|---|---|
| `added`, `moved` | the new names; whether those that stay have another order |
| `removed` | `[{ name, objects }]`: how many objects have a value other than `nil` in it |
| `renamed`, `open` | what `renamed` has said; whether it still has to be said |
| `classes` | `[{ name, objects }]`, the class and those below it that have objects |
| `users` | the methods that have to come along corrected: `why` is null where one uses a variable that goes, else it says why the new name can't come into it by itself |
| `methods` | those that get the new name by themselves, in the same save |

## Changed instance variables

`define_class` of a `layoutChanging` header answers `classChanged`, the version unchanged, with
`variables` (the names added), `objects` (how many instances that existed have changed, those of
the subclasses included), `changes`, and `report`, which says it in a sentence: "412 objects no longer have
`limit`", "`ceiling` is called `limit` now in 412 objects, and its values stay", "the order of the variables has
changed, every value stays". Tell it to the user.

- **Values go on the user's yes alone.** A variable left out of the header is gone with the values in it, and
  nothing brings them back. `classify_class` says how many objects have one ("412 objects have a value in `limit`.
  Remove it, and the values are gone."), and `removed: { "limit": 412 }` tells `define_class` that you know it; it is refused
  without that. Then a dialog asks the user, with the number of now, on a class of your own too. If more objects have a value
  by the time of their yes, it asks again. Tell them before the call what goes, so that the dialog is no surprise.
- **Another name is said, never guessed.** `renamed: { "ceiling": "limit" }` keeps the values, and the new name comes
  into the source of each method that uses the variable, in the subclasses too; their files are written.
  `{}` says that none is the same. Without it the header is refused, with the words to send. A
  method with an argument or a temporary of the new name is refused by name: send it corrected;
- each instance has the variables at once, wherever it lies (a process's region, an actor's, a shared
  one, lent or in transfer), a new one holding `nil`; the other values, identity and hash stay; no method of an
  instance runs. A transaction that runs begins again with the new layout;
- `methods` come along, each that exists with its `base`, and one of a subclass with its `class`: compiled for the
  new layout first, a failure refuses everything (`compileFailed`, each listed). So does a method that uses a
  variable which goes and isn't among them: the refusal has its source and its `base`. The comment, the category and a class
  variable may change in the same call. Any other header change takes no methods (`save_method`);
- a method of the class or of one below it that used a class variable or a global by a new
  variable's name is compiled anew and means the variable; `warnings` names it;
- the image stops once, as long as a collection of its whole memory. It needs room for a copy of what
  is alive: `refused` with reason `ResourceExhausted` says how much is missing under a
  `--heap-limit` that was given (the default limit may be passed for the moment of the change);
- the class keeps its identity and version: nothing is retired.

From Smalltalk code: `PackageManager apply: (ClassUpdate className: aSymbol definition: aHeader
comment: aStringOrNil methods: { { #instance. source. category } } renamed: { #ceiling -> #limit })`, a method of a
subclass with its class's name as a fourth element.

```smalltalk run
| old |
PackageManager apply: (PackageDefinition name: #Bank).
PackageManager apply: (ClassSave
    package: #Bank
    definition: 'Class { #name : #Giro, #superclass : #IdentityObject, #instVars : [ ''owner'' ] }'
    comment: 'An account.'
    newVersion: false
    methods: { { #instance. 'owner: aString owner := aString'. 'accessing' } }).
old := (Smalltalk at: #Giro) new owner: 'Ada'; yourself.
PackageManager apply: (ClassUpdate
    className: #Giro
    definition: 'Class { #name : #Giro, #superclass : #IdentityObject, ',
        '#instVars : [ ''owner'', ''currency'' ] }'
    comment: nil
    methods: {
        { #instance. 'currency ^ currency ifNil: [ #chf ]'. 'accessing' }.
        { #instance. 'text ^ owner, '' '', self currency'. 'printing' } }).
old text
"=> 'Ada chf'"
```

**Subclasses of `RemoteObject`** keep the variables they have: other nodes, and the homes that keep
such objects, know them as they are. The change is `descriptorChanging` with `newVersionPossible`
false, and `reason` says what to do instead (define a class of another name and move the contents
over). `newVersion: true` is carried out if you insist, with a warning: two classes of one name.

## New versions

`define_class` with `newVersion: true` (reply `classVersioned`, `version` one higher):

1. compiles every method of the old class and its class side from its source against the new
   header, the methods given in the call replacing those of their selectors; any failure refuses
   the whole change, listing the failures, before anything happens;
2. defines a fresh class: a fresh equality domain for a value class, a fresh layout for an
   identity class;
3. installs the methods, runs the new class-side `initialize` (its class-side state starts afresh),
   seals it;
4. rebinds the name; code compiled afterwards, and every method that names the class, reaches the
   new version.

The old class stays, **retired**: `list_classes` lists it with `"retired": true` and its version,
`describe_class` takes its `identityHash` to show it. Its instances keep their class, layout,
equality and hash; nothing is migrated, and building replacements is the application's own code.
Refused: a class with subclasses ("a new version of a class with subclasses is refused (Rect,
Square)"), a class of the kernel's packages.

```smalltalk run
| old new p q |
PackageManager apply: (PackageDefinition name: #Sketch).
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Point2, #superclass : #ValueObject, #kind : #value, ',
        '#fields : [ #x, #y ], #category : ''Sketch'' }'
    comment: 'A point.'
    newVersion: false
    methods: {
        { #class. 'x: ax y: ay ^ self basicNew setX: ax y: ay; complete'. 'instance creation' }.
        { #instance. 'setX: ax y: ay x := ax. y := ay'. 'initialization' } }).
old := Smalltalk at: #Point2.
p := old x: 1 y: 2.
PackageManager apply: (ClassSave
    package: #Sketch
    definition: 'Class { #name : #Point2, #superclass : #ValueObject, #kind : #value, ',
        '#fields : [ #x, #y ], #equalityKey : [ #x ], #category : ''Sketch'' }'
    comment: 'A point compared by x.'
    newVersion: true
    methods: #()).
new := Smalltalk at: #Point2.
q := new x: 1 y: 2.
{ old == new. p class == old. p = q. (new x: 1 y: 3) = q }
"=> #(false true false true)"
```

The old point keeps its class and never equals a new one; the new version's methods are the old
ones recompiled, and its points compare by `x` alone.
