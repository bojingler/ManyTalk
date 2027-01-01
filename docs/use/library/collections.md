# Collections

*Library reference. Learn it first: [3. Everyday words](../../learn/03-everyday-words.md).*

Lists, sets, dictionaries, and what all of them understand. The names are those of standard Smalltalk.

```smalltalk
| prices |
prices := OrderedCollection new.
prices add: 30; add: 10; add: 20.
{ prices size. prices first. prices sorted. prices inject: 0 into: [ :sum :each | sum + each ] }
"=> #(3 30 #(10 20 30) 60)"
```

## Which one for what

| You want | Take | |
|---|---|---|
| a list that grows and shrinks | `OrderedCollection` | adding and removing at both ends is cheap |
| a list of fixed length, with places to fill | `Array new: 10`, or `{ 1. 2. 3 }` | |
| a list that stays as you have written it | `#(1 2 3)`, a `LiteralArray` | [literals](../language/source-text.md#arrays) |
| a list that is always in order | `SortedCollection` | |
| the numbers from 1 to 10 | `1 to: 10`, an `Interval` | a value; it keeps three numbers, not ten |
| each thing once | `Set` | |
| how often each thing occurs | `Bag` | |
| a value for each key | `Dictionary` | |
| the last in, the first out | `Stack` | `push:`, `pop`, `top` |
| sets and keys compared by `==` | `IdentitySet`, `IdentityDictionary` | |
| members that vanish when nothing else holds them | `WeakIdentitySet`, `WeakIdentityKeyDictionary` | [weak references](../language.md#weak-references) |
| elements that are computed when somebody reads them | `Generator` | [below](#elements-on-demand) |
| bytes | `ByteArray`, a value, and `ByteBuffer`, which can be changed | [text and streams](text-and-streams.md) |
| something that several processes change | `SharedDictionary`, `SharedQueue`, `SharedStorage` | [below](#in-several-processes) |

Make one empty with `new`, filled with `with:`, `with:with:` and so on up to four, or from another with `withAll:`. `asOrderedCollection`, `asArray`,
`asSet`, `asBag`, `asDictionary` and `asSortedCollection` turn one into another.

## What all of them understand

| Message | Answers |
|---|---|
| `do: [ :each \| … ]`, `do: [ … ] separatedBy: [ … ]` | the collection, after the block has run for each element |
| `collect:`, `select:`, `reject:` | the results; the elements that fit; those that don't |
| `detect: [ … ] ifNone: [ … ]` | the first that fits |
| `inject: 0 into: [ :sum :each \| … ]` | one value from all |
| `fold: [ :a :b \| … ]` | the same without a beginning, for at least one element |
| `anySatisfy:`, `allSatisfy:`, `noneSatisfy:`, `count:` | whether some, all or none fit, and how many |
| `includes:`, `occurrencesOf:`, `size`, `isEmpty`, `notEmpty` | |
| `sum`, `sum: [ … ]`, `max`, `min`, `average`, `detectMax: [ … ]`, `detectMin: [ … ]` | `sum` of nothing is 0 |
| `groupedBy: [ … ]` | a `Dictionary` with a list for each answer of the block |
| `flatCollect: [ … ]`, `flattened` | one list from several |
| `union:`, `intersection:`, `difference:` | |
| `sorted`, `sorted: [ :a :b \| … ]` | a new `Array` in order |
| `ifEmpty: [ … ] ifNotEmpty: [ :all \| … ]` | |

```smalltalk
(#('pen' 'ink' 'paper') groupedBy: [ :word | word size ]) at: 3
"=> #('pen' 'ink')"
```

```smalltalk
| numbers |
numbers := #(5 3 8).
{ numbers detect: [ :each | each even ] ifNone: [ 0 ]. numbers anySatisfy: [ :each | each > 7 ]. numbers count: [ :each | each odd ].
  numbers max. numbers average. numbers detectMin: [ :each | each ]. numbers union: #(3 4) }
"=> #(8 true 2 8 (16/3) 3 #(5 3 8 4))"
```

Lists have more, because their elements have a place, counted from 1:

| Message | |
|---|---|
| `at: 2`, `at: 2 ifAbsent: [ … ]`, `at: 2 put: 'x'`, `first`, `last` | one element |
| `first: 3`, `last: 3`, `allButFirst`, `allButLast`, `copyFrom: 2 to: 4` | a part, as a new list |
| `indexOf:`, `findFirst: [ … ]` | a place, or 0 |
| `,`, `copyWith:`, `copyWithout:`, `copyReplaceAll:with:`, `reversed` | a new list |
| `doWithIndex: [ :each :i \| … ]`, `keysAndValuesDo: [ :i :each \| … ]`, `withIndexCollect:`, `reverseDo:`, `pairsDo:` | |
| `with: another do: [ :a :b \| … ]`, `with:collect:` | two lists side by side, of the same length |

```smalltalk
| letters |
letters := #(a b c d).
{ letters first: 2. letters allButFirst. letters copyFrom: 2 to: 3. letters indexOf: #c. letters indexOf: #z. letters copyWithout: #b.
  letters with: #(1 2 3 4) collect: [ :name :i | name size + i ] }
"=> #(#(#a #b) #(#b #c #d) #(#b #c) 3 0 #(#a #c #d) #(2 3 4 5))"
```

`OrderedCollection` adds with `add:`, `addFirst:`, `addAll:` and `add:beforeIndex:`, and removes with `removeFirst`, `removeLast`, `remove:` and
`removeIndex:`. `add:` answers what was added, not the collection. So a cascade ends in `yourself`:

```smalltalk
{ OrderedCollection new add: 1; add: 2. OrderedCollection new add: 1; add: 2; yourself }
"=> #(2 an OrderedCollection(1 2))"
```

`collect:` and `select:` answer a collection of the same kind. The exceptions: an `Interval` and a literal array answer an `Array`. To `collect:` a
`ByteArray` answers an `Array` too, and a sorted collection an `OrderedCollection`. With a `String`, `collect:` must answer characters; for anything else say `asArray` first:

```smalltalk
'abc' asArray collect: [ :each | each asInteger ]
"=> #(97 98 99)"
```

## Dictionaries

| Message | |
|---|---|
| `at: #pen put: 3`, `at: #pen` | |
| `at: #pen ifAbsent: [ 0 ]`, `at: #pen ifPresent: [ :price \| … ]` | `ifPresent:` answers `nil` without the key |
| `at: #pen ifAbsentPut: [ … ]` | looks it up, and puts the block's answer there first if need be |
| `removeKey:`, `removeKey:ifAbsent:` | |
| `includesKey:`, `includes:` | the second looks among the values |
| `keys`, `values`, `associations` | an `Array` each |
| `keysAndValuesDo:`, `keysDo:`, `do:` | `do:`, `collect:`, `select:` and `detect:` work on the values |

```smalltalk
| stock |
stock := { #pen -> 3. #ink -> 1 } asDictionary.
stock at: #pen put: (stock at: #pen) + 1.
(stock collect: [ :count | count * 10 ]) at: #pen
"=> 40"
```

```smalltalk
| stock |
stock := { #pen -> 3 } asDictionary.
{ stock at: #ink ifAbsentPut: [ 9 ]. stock includesKey: #ink. stock includes: 3. stock keys size. stock at: #no ifPresent: [ :count | count ]. stock removeKey: #pen }
"=> #(9 true true 2 nil 3)"
```

`collect:` answers a dictionary with the same keys, as in Pharo. Other Smalltalks answer a `Bag`.

Keys are compared with `=`. So `1` and `1.0` are one key, and `'pen'` and `#pen` are two, for a string equals no symbol:

```smalltalk
| stock |
stock := Dictionary new.
stock at: 'pen' put: 3.
{ stock at: #pen ifAbsent: [ 0 ]. stock at: ('p' , 'en') }
"=> #(0 3)"
```

`Set`, `Bag` and `Dictionary` promise no order. Sort what you show: `stock keys sorted do: …`.

**A key that changes is lost.** An `OrderedCollection`, a `Set` or another collection is equal to one with [the same contents](#equal-the-same-a-copy). If it is
a key or a member of a set and then changes, nobody finds it there, until the collection that holds it gets `rehash`:

```smalltalk
| teams red |
red := Set with: 'Ann'.
teams := Set with: red.
red add: 'Bob'.
{ teams includes: red. teams rehash; includes: red }
"=> #(false true)"
```

Better take values as keys: numbers, strings, symbols, or [a class of your own](../language/values.md).

## Sorting

`sorted` and `sorted: [ :a :b | … ]` answer a new `Array`. The block says whether `a` may stand before `b`. With `<=` elements of the same rank
keep their order, with `<` they don't:

```smalltalk
{ #('bb' 'aa' 'c') sorted: [ :a :b | a size <= b size ].
  #('bb' 'aa' 'c') sorted: [ :a :b | a size < b size ] }
"=> #(#('c' 'bb' 'aa') #('c' 'aa' 'bb'))"
```

Nothing sorts a list in place: there is no `sort`. A `SortedCollection` keeps its order while you add to it, and refuses what would break it, such as
`addFirst:` and `at:put:`:

```smalltalk
| ranking |
ranking := #(30 10 20) asSortedCollection: [ :a :b | a >= b ].
ranking add: 25.
ranking asArray
"=> #(30 25 20 10)"
```

For long lists there is [`parallelSort`](parallel-collections.md).

## At the bounds

A collection doesn't make up an answer. Where there is none, it signals, unless you say what then:

| You ask | It signals | Ask so |
|---|---|---|
| a place that isn't there: `at: 9`, `first` of nothing, `copyFrom: 2 to: 9` | `SubscriptOutOfBounds` | `at: 9 ifAbsent: [ … ]` |
| a key that isn't there | `KeyNotFound` | `at: #x ifAbsent: [ … ]` |
| an element that isn't there: `remove:`, `detect:` | `Error` | `remove: 5 ifAbsent: [ … ]`, `detect: … ifNone: [ … ]` |
| something of nothing: `removeFirst`, `max`, `fold:`, `average`, `pop` | `Error` | `ifEmpty:` |
| a list to grow that can't: `Array add:` | `Error` | `copyWith:`, or an `OrderedCollection` |
| a literal to change: `#(1 2) at: 1 put: 9` | `ImmutableError` | `#(1 2) asArray` |

```smalltalk
(OrderedCollection new: 5) at: 1 put: 'pen'
"=> subscript out of bounds: 1"
```

`new: 5` makes room for five elements, but there are none yet. An `Array new: 5` has five, all `nil`.

- A `Set` and a `Bag` don't take `nil`.
- `indexOf:` and `findFirst:` answer 0 when they find nothing, and `keyAtValue:` answers `nil`.

**Don't change what you are walking.** Nothing tells you if the block of `do:` changes its own collection:

| The block | In an `OrderedCollection` | In a `Set` or a `Dictionary` |
|---|---|---|
| removes the element that it was given | the next one is left out each time, and for each of these it gets a `nil` at the end | some are left out |
| adds elements | they aren't walked | some of them are walked |

A list does the same in Pharo. Walk a copy, or choose first:

```smalltalk
| numbers |
numbers := (1 to: 10) asOrderedCollection.
numbers copy do: [ :each | each even ifTrue: [ numbers remove: each ] ].
numbers
"=> an OrderedCollection(1 3 5 7 9)"
```

## Equal, the same, a copy

Two lists are equal if they are of the same class and have equal elements in the same order. Two dictionaries are equal if they have equal keys
with equal values. An `Array` and a literal array are [never equal](../language/source-text.md#arrays), nor is a list ever equal to an interval.

Two sets are equal if they have equal elements, in whatever order, and two bags if each element is as often in the one as in the other. Two
stacks are equal as two lists are.

```smalltalk
{ (Set withAll: #(1 2)) = (Set withAll: #(2 1)).
  'listen' asBag = 'silent' asBag.
  (Bag withAll: #(1 1 2)) = (Bag withAll: #(1 2 2)).
  (Set withAll: #(1 2)) = (OrderedCollection withAll: #(1 2)) }
"=> #(true true false false)"
```

- The class counts here too. A `Set` is never equal to an `IdentitySet` or to a subclass of `Set`, nor a `Dictionary` to an `IdentityDictionary`.
- Two `IdentitySet`s are equal if they hold the same objects, and not only equal ones.
- Two collections of different size cost no look at an element. As a key or as a member of a set, a `Set` is asked for all of its elements,
  and a list for the first eight.
- A `WeakIdentitySet`, a `WeakIdentityKeyDictionary`, a `Generator` and the shared collections, such as `SharedDictionary`, equal only themselves.
- A collection that holds itself can't be a key: the search for it doesn't end, until the stack is full.

A collection doesn't own its elements. It only knows them, and the same object may be in several. So `copy` makes a new collection with the same
elements, and a change inside an element shows in both. `deepCopy` copies the elements too.

```smalltalk
| list copy |
list := OrderedCollection with: (OrderedCollection with: 1).
copy := list copy.
copy add: 2.
copy first add: 9.
list
"=> an OrderedCollection(an OrderedCollection(1 9))"
```

## Elements on demand

A `Generator` runs its block only as far as somebody reads:

```smalltalk
| squares |
squares := Generator on: [ :out | (1 to: 1000000) do: [ :i | out yield: i * i ] ].
{ squares next. squares next. squares next }
"=> #(1 4 9)"
```

`next`, `peek`, `atEnd` and `do:` read it, and `select:` and `collect:` answer another one. `close` ends it early. The block runs in a process of its
own. So it takes along [what may cross](plans.md), and yields only that.

## In several processes

A collection belongs to the process that has made it. What another process may do with it:

| You want | Do this |
|---|---|
| children read it while you wait | [lend it](plans.md#lending), for nothing is copied then. `#( … ) parallelCollect:` reads its own receiver without that |
| several children each fill a part of an `Array` | [lend each its part](plans.md#lending) |
| another process only needs the contents | give it `asArray asReadOnlyCopy`, or `asLiteralArray`. Their elements must be allowed to cross too |
| several processes change it | take a shared one |

```smalltalk
| list frozen |
list := OrderedCollection withAll: #(3 1 2).
frozen := list asArray asReadOnlyCopy.
[ frozen max ] future value
"=> 3"
```

A `SharedDictionary`, a `SharedQueue` and a `SharedCache` keep their contents in a shared storage. The object itself is yours. **What goes to another
process is its `reference`,** and that makes a dictionary over the same contents there:

```smalltalk
| visits shared |
visits := SharedDictionary new: 32.
visits at: #home put: 1.
shared := visits reference.
[ (SharedDictionary on: shared) at: #home put: 2 ] future value.
visits at: #home
"=> 2"
```

They take only what can be shared. A change that reads and writes needs a [transaction](transactions.md#what-can-be-shared). What each of them is for, and its messages:
[Shared collections](shared-collections.md).

## If you come from Pharo

| In Pharo | Here |
|---|---|
| `aList sort`, `aList sort: [ … ]` | `sorted`, which answers a new `Array` |
| `(aList collect: [ … ]) = #(2 4)` is true | false: [a literal equals literals alone](../language/source-text.md#arrays). So is `(1 to: 3) = #(1 2 3)` |
| a `Set` and an `IdentitySet` with the same elements are equal | [they aren't](#equal-the-same-a-copy): the class counts |
| `aSet add: nil` | an error |
| `detect: [ … ] ifNone: nil` | `ifNone: [ nil ]`. Where an answer is computed, it takes a block |
| `#() sum` is an error | 0 |
| `aDictionary keyAtValue: 9` is an error without such a value | `nil` |
| `Dictionary withAll: { #a -> 1 }` takes the associations as values | as keys with their values |
| `removeAllSuchThat:`, `removeAt:`, `insert:before:` | `reject:`, `removeIndex:`, `add:before:` |
| `second`, `third`, `lastIndexOf:`, `pairsCollect:`, `allPairsDo:`, `#size ascending`, `newFrom:` for a list | not there |

```smalltalk
{ #() sum. (1 to: 3) = #(1 2 3). (Dictionary withAll: { #a -> 1 }) at: #a. (OrderedCollection withAll: #(1 2)) add: 9 before: 2; yourself }
"=> #(0 false 1 an OrderedCollection(1 9 2))"
```

**See also:** [Parallel collections](parallel-collections.md), [Text and streams](text-and-streams.md), [Numbers](numbers.md)
