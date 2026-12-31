# Library audit: ANSI's protocols and the everyday selectors against the corpus

Round L's first slice, L0 (the administrator's decision D168; [roadmap](../roadmap.md), "Round L,
the everyday library"). A document, with no code: it compares the corpus, selector by selector,
with the protocols of the ANSI Smalltalk standard and with the selectors applications commonly use
in Pharo 12 and VisualWorks 7.x, this project's oracles, and it fixes the scope of the library
slices that follow. The corpus is main's at 0df285ad (2026-12-07); the TESSERA branch was read at
008bc3f5 (2026-12-08).

Contents:

1. [How the audit was made](#1-how-the-audit-was-made)
2. [The counts](#2-the-counts)
3. [ANSI's protocols, selector by selector](#3-ansis-protocols-selector-by-selector)
4. [The everyday selectors](#4-the-everyday-selectors-of-pharo-and-visualworks)
5. [What the TESSERA branch already brings](#5-what-the-tessera-branch-already-brings)
6. [Defects and differences found on the way](#6-defects-and-differences-found-on-the-way)
7. [The scope per slice](#7-the-scope-per-slice)
8. [Decisions before L1](#8-decisions-before-l1)
9. [Proposed compatibility rows](#9-proposed-compatibility-rows)

## 1. How the audit was made

**The standard.** The reference is the public draft of the ANSI standard (NCITS J20 draft of
December 1997, revision 1.9, of what became NCITS 319-1998), chapter 5, the standard class
library: §5.3 fundamental, §5.4 valuable, §5.5 exception, §5.6 numeric, §5.7 collection, §5.8 date
and time, §5.9 stream and §5.10 file stream protocols. The selectors are each protocol's own
"Messages" list as the draft gives it, refinements included: a message a protocol refines (`new`
in `<Array factory>`, `printString` in `<Float>`) counts again in that protocol, because a class
conforming to it must honour the refinement. The draft lists 93 protocols with 522 such entries;
11 protocols have no messages of their own (`<Exception>`, `<Array>`, `<WriteStream>`, …): they
name the class that conforms, and their messages are counted where they are defined. Three of the
draft's slips are read as meant: `<number>`'s list prints `operand` for `/`,
`<MessageNotUnderstood>` lists `message` twice, and `<ByteArray factory>` prints `new` for
`new:`.

**The answers.** For each selector, on the classes named under each protocol:

- **present**: it is there and works as the standard specifies — where the standard leaves a
  behaviour implementation-defined, the corpus's choice is named;
- **different**: it is there but behaves otherwise, with the compatibility row that records the
  difference (or a proposed row, section 9), the specification section that makes it
  intentional, or the slice that removes it;
- **missing**: it is not there. A selector present on some of the checked classes and not on others
  counts as missing, with where it is present: a `String` that lacks `occurrencesOf:` does not
  conform to `<collection>`, however many `Collection` subclasses have it.

The answers come from the sources (`corpus/**/*.st`, inheritance followed through the class
definitions, extensions included), and wherever the source left a doubt, from a one-line
evaluation (`manytalk run --reference --eval`) in an image built from this tree's corpus: more
than a hundred evaluations, among them every behaviour section 6 reports.

**The everyday selectors** (section 4) are those applications commonly send in Pharo 12 and
VisualWorks 7.x and ANSI does not define: reflection, copying, printing, strings, collections,
numbers, streams, assertions, random numbers, and date and time (row 11). The dialect column says
which oracle has the selector; it is drawn from the two class libraries as documented, not from a
running oracle, and "list" marks the selector the administrator's own list of D168's survey named.
The answers are the same three.

**The slices** in the tables' last column are those of section 7: L1a and L1c (round L's L1 in two
parts, decision 8), L1b, L3, L4, M10 (D168's Unicode deferral), "parcel" for the compatibility
parcel, and "—" where nothing is planned.

## 2. The counts

| Group | Messages | Present | Different | Missing |
|---|---|---|---|---|
| Fundamental (§5.3) | 60 | 57 | 1 | 2 |
| Valuable (§5.4) | 15 | 11 | 0 | 4 |
| Exception (§5.5) | 42 | 35 | 4 | 3 |
| Numeric (§5.6) | 100 | 52 | 8 | 40 |
| Collection (§5.7) | 210 | 113 | 7 | 90 |
| Date and time (§5.8) | 54 | 0 | 0 | 54 |
| Stream (§5.9) | 30 | 23 | 0 | 7 |
| File stream (§5.10) | 11 | 0 | 0 | 11 |
| **All** | **522** | **291** | **20** | **211** |

**The everyday selectors:**

| Area | Selectors | Present | Different | Missing |
|---|---|---|---|---|
| Reflection | 60 | 40 | 0 | 20 |
| Copying | 4 | 2 | 0 | 2 |
| Printing | 15 | 6 | 1 | 8 |
| Strings | 41 | 16 | 2 | 23 |
| Collections | 64 | 13 | 2 | 49 |
| Numbers | 20 | 9 | 0 | 11 |
| Streams | 16 | 11 | 0 | 5 |
| Assert | 4 | 0 | 0 | 4 |
| Random | 5 | 0 | 0 | 5 |
| Date and time | 16 | 0 | 0 | 16 |
| **All** | **245** | **97** | **5** | **143** |

**Per protocol** (the protocols without messages of their own left out):

| § | Protocol | Messages | Present | Different | Missing |
|---|---|---|---|---|---|
| 5.3.1 | `<Object>` | 23 | 22 | 1 | 0 |
| 5.3.2 | `<nil>` | 1 | 1 | 0 | 0 |
| 5.3.3 | `<boolean>` | 12 | 12 | 0 | 0 |
| 5.3.4 | `<Character>` | 10 | 9 | 0 | 1 |
| 5.3.5 | `<Character factory>` | 5 | 5 | 0 | 0 |
| 5.3.6 | `<failedMessage>` | 2 | 2 | 0 | 0 |
| 5.3.8 | `<classDescription>` | 5 | 4 | 0 | 1 |
| 5.3.9 | `<instantiator>` | 1 | 1 | 0 | 0 |
| 5.3.10 | `<Object class>` | 1 | 1 | 0 | 0 |
| 5.4.1 | `<valuable>` | 2 | 1 | 0 | 1 |
| 5.4.2 | `<niladicValuable>` | 6 | 5 | 0 | 1 |
| 5.4.3 | `<niladicBlock>` | 3 | 3 | 0 | 0 |
| 5.4.4 | `<monadicValuable>` | 2 | 1 | 0 | 1 |
| 5.4.6 | `<dyadicValuable>` | 2 | 1 | 0 | 1 |
| 5.5.1 | `<exceptionDescription>` | 5 | 2 | 2 | 1 |
| 5.5.2 | `<exceptionSignaler>` | 2 | 2 | 0 | 0 |
| 5.5.3 | `<exceptionBuilder>` | 1 | 1 | 0 | 0 |
| 5.5.4 | `<signaledException>` | 10 | 8 | 0 | 2 |
| 5.5.5 | `<exceptionSelector>` | 2 | 2 | 0 | 0 |
| 5.5.6 | `<exceptionInstantiator>` | 2 | 2 | 0 | 0 |
| 5.5.7 | `<Exception class>` | 3 | 3 | 0 | 0 |
| 5.5.9 | `<Notification class>` | 1 | 1 | 0 | 0 |
| 5.5.10 | `<Notification>` | 2 | 2 | 0 | 0 |
| 5.5.11 | `<Warning class>` | 1 | 1 | 0 | 0 |
| 5.5.12 | `<Warning>` | 1 | 1 | 0 | 0 |
| 5.5.13 | `<Error class>` | 1 | 1 | 0 | 0 |
| 5.5.14 | `<Error>` | 2 | 2 | 0 | 0 |
| 5.5.15 | `<ZeroDivide factory>` | 2 | 1 | 1 | 0 |
| 5.5.16 | `<ZeroDivide>` | 2 | 1 | 1 | 0 |
| 5.5.17 | `<MessageNotUnderstoodSelector>` | 1 | 1 | 0 | 0 |
| 5.5.18 | `<MessageNotUnderstood>` | 3 | 3 | 0 | 0 |
| 5.5.19 | `<exceptionSet>` | 1 | 1 | 0 | 0 |
| 5.6.1 | `<magnitude>` | 7 | 4 | 0 | 3 |
| 5.6.2 | `<number>` | 42 | 27 | 6 | 9 |
| 5.6.3 | `<rational>` | 2 | 0 | 0 | 2 |
| 5.6.4 | `<Fraction>` | 3 | 2 | 1 | 0 |
| 5.6.5 | `<integer>` | 18 | 10 | 0 | 8 |
| 5.6.6 | `<scaledDecimal>` | 1 | 0 | 0 | 1 |
| 5.6.7 | `<Float>` | 14 | 7 | 0 | 7 |
| 5.6.8 | `<floatCharacterization>` | 12 | 2 | 0 | 10 |
| 5.6.9 | `<Fraction factory>` | 1 | 0 | 1 | 0 |
| 5.7.1 | `<collection>` | 23 | 17 | 0 | 6 |
| 5.7.2 | `<abstractDictionary>` | 19 | 14 | 2 | 3 |
| 5.7.5 | `<extensibleCollection>` | 5 | 5 | 0 | 0 |
| 5.7.6 | `<Bag>` | 4 | 0 | 0 | 4 |
| 5.7.7 | `<Set>` | 3 | 3 | 0 | 0 |
| 5.7.8 | `<sequencedReadableCollection>` | 28 | 11 | 0 | 17 |
| 5.7.9 | `<Interval>` | 12 | 6 | 0 | 6 |
| 5.7.10 | `<readableString>` | 15 | 11 | 0 | 4 |
| 5.7.11 | `<symbol>` | 2 | 2 | 0 | 0 |
| 5.7.12 | `<sequencedCollection>` | 6 | 0 | 2 | 4 |
| 5.7.13 | `<String>` | 1 | 1 | 0 | 0 |
| 5.7.16 | `<sequencedContractibleCollection>` | 3 | 2 | 0 | 1 |
| 5.7.17 | `<SortedCollection>` | 11 | 0 | 0 | 11 |
| 5.7.18 | `<OrderedCollection>` | 13 | 4 | 0 | 9 |
| 5.7.19 | `<Interval factory>` | 2 | 2 | 0 | 0 |
| 5.7.20 | `<collection factory>` | 2 | 2 | 0 | 0 |
| 5.7.21 | `<Dictionary factory>` | 3 | 2 | 1 | 0 |
| 5.7.22 | `<IdentityDictionary factory>` | 3 | 2 | 1 | 0 |
| 5.7.23 | `<initializableCollection factory>` | 5 | 4 | 0 | 1 |
| 5.7.24 | `<Array factory>` | 7 | 7 | 0 | 0 |
| 5.7.25 | `<Bag factory>` | 7 | 0 | 0 | 7 |
| 5.7.26 | `<ByteArray factory>` | 7 | 3 | 0 | 4 |
| 5.7.27 | `<OrderedCollection factory>` | 7 | 6 | 0 | 1 |
| 5.7.28 | `<Set factory>` | 7 | 6 | 0 | 1 |
| 5.7.29 | `<SortedCollection factory>` | 8 | 0 | 0 | 8 |
| 5.7.30 | `<String factory>` | 7 | 3 | 1 | 3 |
| 5.8.1 | `<DateAndTime>` | 28 | 0 | 0 | 28 |
| 5.8.2 | `<Duration>` | 17 | 0 | 0 | 17 |
| 5.8.3 | `<Duration factory>` | 3 | 0 | 0 | 3 |
| 5.8.4 | `<DateAndTime factory>` | 6 | 0 | 0 | 6 |
| 5.9.1 | `<sequencedStream>` | 7 | 6 | 0 | 1 |
| 5.9.2 | `<gettableStream>` | 11 | 8 | 0 | 3 |
| 5.9.3 | `<collectionStream>` | 1 | 1 | 0 | 0 |
| 5.9.4 | `<puttableStream>` | 6 | 5 | 0 | 1 |
| 5.9.5 | `<ReadStream>` | 2 | 2 | 0 | 0 |
| 5.9.9 | `<ReadStream factory>` | 1 | 1 | 0 | 0 |
| 5.9.10 | `<ReadWriteStream factory>` | 1 | 0 | 0 | 1 |
| 5.9.11 | `<WriteStream factory>` | 1 | 0 | 0 | 1 |
| 5.10.1 | `<FileStream>` | 4 | 0 | 0 | 4 |
| 5.10.2 | `<readFileStream>` | 2 | 0 | 0 | 2 |
| 5.10.4 | `<FileStream factory>` | 5 | 0 | 0 | 5 |

What the numbers say:

- **The fundamental, valuable and exception protocols are nearly whole** (103 of 117 present).
  Their gaps are small and mostly names: `argumentCount` (`numArgs` exists), `allSuperclasses`
  (`withAllSuperclasses` exists), `isAlphaNumeric`, ANSI's `tag`, `isNested` and `resignalAs:`.
- **The stream protocols** have 23 of their 30 entries, over the collections they stream. Text is
  the gap: a write stream over a `String` or a `StringBuilder` fails once written to (section 6,
  item 7), the `with:` factories of `WriteStream` and `ReadWriteStream` are missing, and so are
  `close`, `flush`, `nextLine`, `skipTo:` and `nextMatchFor:`.
- **The numeric protocols** lack ANSI's float functions and characterisation (`tan`, `arcSin`,
  `log:`, `epsilon`, `fmax`, …), the bit masks, `roundTo:`, `truncateTo:`, `reciprocal` on
  integers and floats, `numerator` and `denominator` on integers, and `ScaledDecimal`; `//`,
  `\\`, `quo:` and `rem:` by a float zero raise a plain `Error`.
- **The collection protocols** are the largest gap: besides the absent `Bag` and
  `SortedCollection` (30 entries between them and their factories), the sequences lack most of
  ANSI's copying and searching (`copyReplaceAll:with:`, `copyWithout:`, `indexOfSubCollection:`,
  `findFirst:`, `at:ifAbsent:`, `reverse`), `OrderedCollection` its positional adds, and the value
  sequences (`String`, `Symbol`, `Interval`, `ByteArray`) several messages that `Collection` has.
- **Date and time and file streams** are wholly missing, as D168's survey found.

## 3. ANSI's protocols, selector by selector

Each protocol's line gives its counts and the classes it was checked on; "Where" names the class
that defines the selector and its package.

### Fundamental protocols (§5.3)

**5.3.1 `<Object>`** — 23 messages: 22 present, 1 different, 0 missing. Checked on `Object`,
`String`, `SmallInteger`, `OrderedCollection`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `=` | present | `IdentityObject` (Kernel-Objects); `SequenceableCollection` (Kernel-Collections); a value compares by its fields, an identity object by identity (§1.7.4) | — |
| `==` | present | the runtime; no class defines it (§1.7.4) | — |
| `~=` | present | the runtime; no class defines it (§1.7.4) | — |
| `~~` | present | the runtime; no class defines it (§1.7.4) | — |
| `class` | present | `Object` (Kernel-Objects) | — |
| `copy` | different | `Object`, `ValueObject`, `IdentityObject` (Kernel-Objects); a value answers itself, as ANSI's identity objects do; an array literal, a value (ADR-042), and a read-only Array answer themselves too (row 2); a region-0 or shared region's object is copied inside `Transaction atomic:`, one consistent state (slice WS-K72, D178), and the `Kernel-Shared` facilities answer a snapshot (`SharedDictionary`, a `Dictionary`) or refuse (compatibility row 51) | — |
| `doesNotUnderstand:` | present | `Object` (Kernel-Objects) | — |
| `error:` | present | `Object` (Kernel-Objects) | — |
| `hash` | present | `IdentityObject` (Kernel-Objects); `SequenceableCollection` (Kernel-Collections); a value compares by its fields, an identity object by identity (§1.7.4) | — |
| `identityHash` | present | the runtime; no class defines it (§1.7.4) | — |
| `isKindOf:` | present | `Object` (Kernel-Objects) | — |
| `isMemberOf:` | present | `Object` (Kernel-Objects) | — |
| `isNil` | present | `Object` (Kernel-Objects) | — |
| `notNil` | present | `Object` (Kernel-Objects) | — |
| `perform:` | present | `Object` (Kernel-Objects) | — |
| `perform:with:` | present | `Object` (Kernel-Objects) | — |
| `perform:with:with:` | present | `Object` (Kernel-Objects) | — |
| `perform:with:with:with:` | present | `Object` (Kernel-Objects) | — |
| `perform:withArguments:` | present | `Object` (Kernel-Objects) | — |
| `printOn:` | present | `Object` (Kernel-Objects); `String` (Kernel-Text); `Number` (Kernel-Numbers); `Collection` (Kernel-Collections) | — |
| `printString` | present | `Object` (Kernel-Objects) | — |
| `respondsTo:` | present | `Object` (Kernel-Objects) | — |
| `yourself` | present | `Object` (Kernel-Objects) | — |

**5.3.2 `<nil>`** — 1 message: 1 present, 0 different, 0 missing. Checked on `UndefinedObject`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `printString` | present | `Object` (Kernel-Objects); `'nil'` | — |

**5.3.3 `<boolean>`** — 12 messages: 12 present, 0 different, 0 missing. Checked on `True`, `False`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `&` | present | `True`, `False` (Kernel-Objects) | — |
| `\|` | present | `True`, `False` (Kernel-Objects) | — |
| `and:` | present | `True`, `False` (Kernel-Objects) | — |
| `eqv:` | present | `Boolean` (Kernel-Objects) | — |
| `ifFalse:` | present | `True`, `False` (Kernel-Objects) | — |
| `ifFalse:ifTrue:` | present | `Boolean` (Kernel-Objects) | — |
| `ifTrue:` | present | `True`, `False` (Kernel-Objects) | — |
| `ifTrue:ifFalse:` | present | `True`, `False` (Kernel-Objects) | — |
| `not` | present | `True`, `False` (Kernel-Objects) | — |
| `or:` | present | `True`, `False` (Kernel-Objects) | — |
| `printString` | present | `Object` (Kernel-Objects) | — |
| `xor:` | present | `Boolean` (Kernel-Objects) | — |

**5.3.4 `<Character>`** — 10 messages: 9 present, 0 different, 1 missing. Checked on `Character`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `=` | present | the runtime, for a value: equal code points | — |
| `asLowercase` | present | `Character` (Kernel-Values); ANSI's ASCII tables; other code points unchanged or false, which ANSI allows; Unicode's properties are M10's (D168) | — |
| `asString` | present | `Character` (Kernel-Values) | — |
| `asUppercase` | present | `Character` (Kernel-Values); ANSI's ASCII tables; other code points unchanged or false, which ANSI allows; Unicode's properties are M10's (D168) | — |
| `codePoint` | present | `Character` (Kernel-Values) | — |
| `isAlphaNumeric` | present (L1a) | `isLetter or: [ self isDigit ]` | L1a |
| `isDigit` | present | `Character` (Kernel-Values) | — |
| `isLetter` | present | `Character` (Kernel-Values); ANSI's ASCII tables; other code points unchanged or false, which ANSI allows; Unicode's properties are M10's (D168) | — |
| `isLowercase` | present | `Character` (Kernel-Values); ANSI's ASCII tables; other code points unchanged or false, which ANSI allows; Unicode's properties are M10's (D168) | — |
| `isUppercase` | present | `Character` (Kernel-Values); ANSI's ASCII tables; other code points unchanged or false, which ANSI allows; Unicode's properties are M10's (D168) | — |

**5.3.5 `<Character factory>`** — 5 messages: 5 present, 0 different, 0 missing. Checked on
`Character class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `codePoint:` | present | `Character class` (Kernel-Values) | — |
| `cr` | present | `Character class` (Kernel-Values) | — |
| `lf` | present | `Character class` (Kernel-Values) | — |
| `space` | present | `Character class` (Kernel-Values) | — |
| `tab` | present | `Character class` (Kernel-Values) | — |

**5.3.6 `<failedMessage>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on `Message`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `arguments` | present | `Message` (Kernel-Objects) | — |
| `selector` | present | `Message` (Kernel-Objects) | — |

**5.3.7 `<selector>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.3.8 `<classDescription>`** — 5 messages: 4 present, 0 different, 1 missing. Checked on
`Object class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `allSubclasses` | present | `Behavior` (Kernel-Objects); classes live in region 0, which every caller may see (§28.4) | — |
| `allSuperclasses` | present (L1a) | `withAllSuperclasses` exists; answer it without the receiver | L1a |
| `name` | present | `Behavior` (Kernel-Objects) | — |
| `subclasses` | present | `Behavior` (Kernel-Objects); classes live in region 0, which every caller may see (§28.4) | — |
| `superclass` | present | `Behavior` (Kernel-Objects) | — |

**5.3.9 `<instantiator>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`Object class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `Behavior` (Kernel-Objects) | — |

**5.3.10 `<Object class>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`Object class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `Behavior` (Kernel-Objects); sends `initialize` (row 18) | — |

### Valuable protocols (§5.4)

**5.4.1 `<valuable>`** — 2 messages: 1 present, 0 different, 1 missing. Checked on `BlockClosure`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `argumentCount` | present (L1a) | `numArgs` exists under Pharo's and VisualWorks' name | L1a |
| `valueWithArguments:` | present | `BlockClosure` (Kernel-Closures) | — |

**5.4.2 `<niladicValuable>`** — 6 messages: 5 present, 0 different, 1 missing. Checked on
`BlockClosure`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `argumentCount` | present (L1a) | `numArgs` exists under Pharo's and VisualWorks' name | L1a |
| `value` | present | `BlockClosure` (Kernel-Closures) | — |
| `whileFalse` | present | `BlockClosure` (Kernel-Closures) | — |
| `whileFalse:` | present | `BlockClosure` (Kernel-Closures) | — |
| `whileTrue` | present | `BlockClosure` (Kernel-Closures) | — |
| `whileTrue:` | present | `BlockClosure` (Kernel-Closures) | — |

**5.4.3 `<niladicBlock>`** — 3 messages: 3 present, 0 different, 0 missing. Checked on
`BlockClosure`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `ensure:` | present | `BlockClosure` (Kernel-Exceptions) | — |
| `ifCurtailed:` | present | `BlockClosure` (Kernel-Exceptions) | — |
| `on:do:` | present | `BlockClosure` (Kernel-Exceptions) | — |

**5.4.4 `<monadicValuable>`** — 2 messages: 1 present, 0 different, 1 missing. Checked on
`BlockClosure`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `argumentCount` | present (L1a) | `numArgs` exists under Pharo's and VisualWorks' name | L1a |
| `value:` | present | `BlockClosure` (Kernel-Closures) | — |

**5.4.5 `<monadicBlock>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.4.6 `<dyadicValuable>`** — 2 messages: 1 present, 0 different, 1 missing. Checked on
`BlockClosure`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `argumentCount` | present (L1a) | `numArgs` exists under Pharo's and VisualWorks' name | L1a |
| `value:value:` | present | `BlockClosure` (Kernel-Closures) | — |

### Exception protocols (§5.5)

**5.5.1 `<exceptionDescription>`** — 5 messages: 2 present, 2 different, 1 missing. Checked on
`Exception`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `defaultAction` | present | `Exception` (Kernel-Exceptions) | — |
| `description` | present (L1a) | `Exception` (Kernel-Exceptions); answers the class's name and ignores the signaler's text, which ANSI says it "should" incorporate (a recommendation): L1a reads the text field itself (`messageText` falls back to `description`), no row | L1a |
| `isResumable` | present | `Exception` (Kernel-Exceptions) | — |
| `messageText` | different | `Exception` (Kernel-Exceptions); without a text it answers `description`, as Pharo does; ANSI answers nil (proposed row P5) | — |
| `tag` | present (L1a) | answers the tag, else `messageText` | L1a |

**5.5.2 `<exceptionSignaler>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on
`Exception`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `signal` | present | `Exception` (Kernel-Exceptions) | — |
| `signal:` | present | `Exception` (Kernel-Exceptions) | — |

**5.5.3 `<exceptionBuilder>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`Exception`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `messageText:` | present | `Exception` (Kernel-Exceptions) | — |

**5.5.4 `<signaledException>`** — 10 messages: 8 present, 0 different, 2 missing. Checked on
`Exception`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `isNested` | present (L1a) | a handler search above the active handler that does not run it (the primitive `exceptionOuter`'s search) | L1a |
| `outer` | present | `Exception` (Kernel-Exceptions) | — |
| `pass` | present | `Exception` (Kernel-Exceptions) | — |
| `resignalAs:` | present (L1a) | unwind to the signal environment, then signal the replacement | L1a |
| `resume` | present | `Exception` (Kernel-Exceptions) | — |
| `resume:` | present | `Exception` (Kernel-Exceptions); a reconstructed exception (across an abort boundary or from a future) refuses first (§18.3, F-34.3-185) | — |
| `retry` | present | `Exception` (Kernel-Exceptions) | — |
| `retryUsing:` | present | `Exception` (Kernel-Exceptions) | — |
| `return` | present | `Exception` (Kernel-Exceptions) | — |
| `return:` | present | `Exception` (Kernel-Exceptions) | — |

**5.5.5 `<exceptionSelector>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on
`Exception class`, `ExceptionSet`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `,` | present | `Exception class`, `ExceptionSet` (Kernel-Exceptions) | — |
| `handles:` | present | `Exception class`, `ExceptionSet` (Kernel-Exceptions) | — |

**5.5.6 `<exceptionInstantiator>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on
`Exception class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `Behavior` (Kernel-Objects) | — |
| `signal` | present | `Exception class` (Kernel-Exceptions) | — |

**5.5.7 `<Exception class>`** — 3 messages: 3 present, 0 different, 0 missing. Checked on
`Exception class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `handles:` | present | `Exception class` (Kernel-Exceptions) | — |
| `new` | present | `Behavior` (Kernel-Objects) | — |
| `signal` | present | `Exception class` (Kernel-Exceptions) | — |

**5.5.8 `<Exception>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.5.9 `<Notification class>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`Notification class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `Behavior` (Kernel-Objects) | — |

**5.5.10 `<Notification>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on
`Notification`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `defaultAction` | present | `Notification` (Kernel-Exceptions) | — |
| `isResumable` | present | `Exception` (Kernel-Exceptions) | — |

**5.5.11 `<Warning class>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`Warning class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `Behavior` (Kernel-Objects) | — |

**5.5.12 `<Warning>`** — 1 message: 1 present, 0 different, 0 missing. Checked on `Warning`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `defaultAction` | present | `Warning` (Kernel-Exceptions); writes the text to the Transcript and resumes nil (implementation-defined) | — |

**5.5.13 `<Error class>`** — 1 message: 1 present, 0 different, 0 missing. Checked on `Error class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `Behavior` (Kernel-Objects) | — |

**5.5.14 `<Error>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on `Error`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `defaultAction` | present | `Error` (Kernel-Exceptions); reports and ends the logical process after its `ensure:` blocks (§8.3; implementation-defined) | — |
| `isResumable` | present | `Error` (Kernel-Exceptions) | — |

**5.5.15 `<ZeroDivide factory>`** — 2 messages: 1 present, 1 different, 0 missing. Checked on
`ZeroDivide class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `dividend:` | different | `ZeroDivide class` (Kernel-Exceptions); answers the exception without signaling it, as Pharo's `(ZeroDivide dividend: x) signal`; ANSI signals (proposed row P6) | — |
| `signal` | present | `Exception class` (Kernel-Exceptions) | — |

**5.5.16 `<ZeroDivide>`** — 2 messages: 1 present, 1 different, 0 missing. Checked on `ZeroDivide`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `dividend` | present | `ZeroDivide` (Kernel-Exceptions) | — |
| `isResumable` | present (L1a) | `Error` (Kernel-Exceptions); false, inherited from `Error`; ANSI and Pharo answer true: L1a aligns it once checked against Level 0 (§25.4: resumable signals may be barriers), no row | L1a |

**5.5.17 `<MessageNotUnderstoodSelector>`** — 1 message: 1 present, 0 different, 0 missing. Checked
on `MessageNotUnderstood class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `handles:` | present | `Exception class` (Kernel-Exceptions) | — |

**5.5.18 `<MessageNotUnderstood>`** — 3 messages: 3 present, 0 different, 0 missing. Checked on
`MessageNotUnderstood`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `message` | present | `MessageNotUnderstood` (Kernel-Exceptions) | — |
| `isResumable` | present | `MessageNotUnderstood` (Kernel-Exceptions) | — |
| `receiver` | present | `MessageNotUnderstood` (Kernel-Exceptions) | — |

**5.5.19 `<exceptionSet>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`ExceptionSet`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `,` | present | `ExceptionSet` (Kernel-Exceptions) | — |

### Numeric protocols (§5.6)

**5.6.1 `<magnitude>`** — 7 messages: 4 present, 0 different, 3 missing. Checked on `Magnitude`,
`SmallInteger`, `Character`, `String`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `<` | present | `Magnitude`, `Character` (Kernel-Values); `Integer` (Kernel-Numbers); `String` (Kernel-Text) | — |
| `<=` | present | `Magnitude` (Kernel-Values); `Integer` (Kernel-Numbers); `String` (Kernel-Text) | — |
| `>` | present | `Magnitude` (Kernel-Values); `Integer` (Kernel-Numbers); `String` (Kernel-Text) | — |
| `>=` | present | `Magnitude` (Kernel-Values); `Integer` (Kernel-Numbers); `String` (Kernel-Text) | — |
| `between:and:` | present (L1c) | on `Magnitude` (Kernel-Values), so numbers and characters have it; `String` lacks it, though ANSI's strings conform to `<magnitude>` | L1c |
| `max:` | present (L1c) | on `Magnitude` (Kernel-Values), so numbers and characters have it; `String` lacks it, though ANSI's strings conform to `<magnitude>` | L1c |
| `min:` | present (L1c) | on `Magnitude` (Kernel-Values), so numbers and characters have it; `String` lacks it, though ANSI's strings conform to `<magnitude>` | L1c |

**5.6.2 `<number>`** — 42 messages: 27 present, 6 different, 9 missing. Checked on `SmallInteger`,
`LargeInteger`, `Float`, `Fraction`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `*` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `+` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `-` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `/` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers); a `Float` receiver or argument divided by zero answers an infinity or NaN (`1 / 0.0` is `Infinity`), the continuation value ANSI allows (implementation-defined); integers and fractions signal `ZeroDivide`; Pharo and VisualWorks signal it for floats too | — |
| `//` | present (L1a) | `Integer`, `Number` (Kernel-Numbers); a `Float` receiver or argument and a zero divisor raise a plain `Error` (`cannot truncate Infinity`), neither the `ZeroDivide` nor the continuation value ANSI allows (§5.6.2.5, §5.6.2.9, §5.6.2.26, §5.6.2.30); integers and fractions signal `ZeroDivide`: L1a signals it, no row | L1a |
| `<` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `=` | present | the runtime, by value across the classes: `1 = 1.0`, `(1/2) = 0.5` | — |
| `>` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `\\` | present (L1a) | `Integer`, `Number` (Kernel-Numbers); a `Float` receiver or argument and a zero divisor raise a plain `Error` (`cannot truncate Infinity`), neither the `ZeroDivide` nor the continuation value ANSI allows (§5.6.2.5, §5.6.2.9, §5.6.2.26, §5.6.2.30); integers and fractions signal `ZeroDivide`: L1a signals it, no row | L1a |
| `abs` | present | `Number`, `Float` (Kernel-Numbers) | — |
| `asFloat` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `asFloatD` | present (L1a) | one binary64 `Float`: answer `asFloat` (proposed row P7 for the globals) | L1a |
| `asFloatE` | present (L1a) | one binary64 `Float`: answer `asFloat` (proposed row P7 for the globals) | L1a |
| `asFloatQ` | present (L1a) | one binary64 `Float`: answer `asFloat` (proposed row P7 for the globals) | L1a |
| `asFraction` | present (L1a) | exact for a `Float`; an integer answers itself | L1a |
| `asInteger` | different | `Integer`, `Number` (Kernel-Numbers); truncates, as Pharo and VisualWorks do; ANSI rounds (proposed row P3) | — |
| `asScaledDecimal:` | present (L1a2) | `Number` (Kernel-Numbers); keeps the receiver's exact value, as Pharo and VisualWorks, where ANSI minimizes the difference at the scale (compatibility row 50) | L1a2 |
| `ceiling` | present | `Integer`, `Number` (Kernel-Numbers) | — |
| `floor` | present | `Integer`, `Number` (Kernel-Numbers) | — |
| `fractionPart` | present | `Number`, `Float` (Kernel-Numbers) | — |
| `integerPart` | present (L1a) | `Number` (Kernel-Numbers); a `Float` answers an `Integer` (`3.5 integerPart` = 3); ANSI, Pharo and VisualWorks answer 3.0: L1a aligns it, no row | L1a |
| `negated` | present | `Number`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `negative` | present | `Number` (Kernel-Numbers) | — |
| `positive` | present | `Number` (Kernel-Numbers) | — |
| `printString` | present | `Object` (Kernel-Objects); a `Fraction` prints as Pharo does (see `<Fraction>`) | — |
| `quo:` | present (L1a) | `Integer`, `Number` (Kernel-Numbers); a `Float` receiver or argument and a zero divisor raise a plain `Error` (`cannot truncate Infinity`), neither the `ZeroDivide` nor the continuation value ANSI allows (§5.6.2.5, §5.6.2.9, §5.6.2.26, §5.6.2.30); integers and fractions signal `ZeroDivide`: L1a signals it, no row | L1a |
| `raisedTo:` | present | `Number` (Kernel-Numbers) | — |
| `raisedToInteger:` | present (L1a) | `raisedToPositiveInteger:` exists | L1a |
| `reciprocal` | present (L1a) | on `Fraction` (Kernel-Numbers); not on `SmallInteger`, `LargeInteger`, `Float` | L1a |
| `rem:` | present (L1a) | `Integer`, `Number` (Kernel-Numbers); a `Float` receiver or argument and a zero divisor raise a plain `Error` (`cannot truncate Infinity`), neither the `ZeroDivide` nor the continuation value ANSI allows (§5.6.2.5, §5.6.2.9, §5.6.2.26, §5.6.2.30); integers and fractions signal `ZeroDivide`: L1a signals it, no row | L1a |
| `rounded` | present | `Integer`, `Float`, `Number` (Kernel-Numbers) | — |
| `roundTo:` | present (L1a) | — | L1a |
| `sign` | present | `Number`, `Float` (Kernel-Numbers) | — |
| `sqrt` | present | `Number`, `Float` (Kernel-Numbers); a negative receiver answers NaN (ANSI leaves it undefined) | — |
| `squared` | present | `Number` (Kernel-Numbers) | — |
| `strictlyPositive` | present | `Number` (Kernel-Numbers) | — |
| `to:` | present | `Number` (Kernel-Numbers) | — |
| `to:by:` | present | `Number` (Kernel-Numbers) | — |
| `to:by:do:` | present | `Number` (Kernel-Numbers) | — |
| `to:do:` | present | `Number` (Kernel-Numbers) | — |
| `truncated` | present | `Integer`, `Float`, `Fraction` (Kernel-Numbers) | — |
| `truncateTo:` | present (L1a) | — | L1a |

**5.6.3 `<rational>`** — 2 messages: 0 present, 0 different, 2 missing. Checked on `SmallInteger`,
`Fraction`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `denominator` | present (L1a) | on `Fraction` (Kernel-Numbers); not on `SmallInteger`; an `Integer` answers itself and 1 | L1a |
| `numerator` | present (L1a) | on `Fraction` (Kernel-Numbers); not on `SmallInteger`; an `Integer` answers itself and 1 | L1a |

**5.6.4 `<Fraction>`** — 3 messages: 2 present, 1 different, 0 missing. Checked on `Fraction`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `denominator` | present | `Fraction` (Kernel-Numbers) | — |
| `numerator` | present | `Fraction` (Kernel-Numbers) | — |
| `printString` | different | `Object` (Kernel-Objects); `'(1/2)'`, as Pharo; ANSI and VisualWorks print `'1/2'` (proposed row P4) | — |

**5.6.5 `<integer>`** — 18 messages: 10 present, 0 different, 8 missing. Checked on `SmallInteger`,
`LargeInteger`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `allMask:` | present (L1a) | — | L1a |
| `anyMask:` | present (L1a) | — | L1a |
| `asScaledDecimal:` | present (L1a2) | `Number` (Kernel-Numbers); the argument's scale, `3 asScaledDecimal: 2` printing `3.00s2`, as Pharo and VisualWorks, where ANSI's refinement gives the scale 0 (compatibility row 50) | L1a2 |
| `bitAnd:` | present | `Integer` (Kernel-Numbers) | — |
| `bitAt:` | present | `Integer` (Kernel-Numbers) | — |
| `bitAt:put:` | present (L1a) | — | L1a |
| `bitOr:` | present | `Integer` (Kernel-Numbers) | — |
| `bitShift:` | present | `Integer` (Kernel-Numbers) | — |
| `bitXor:` | present | `Integer` (Kernel-Numbers) | — |
| `even` | present | `Integer` (Kernel-Numbers) | — |
| `factorial` | present | `Integer` (Kernel-Numbers) | — |
| `gcd:` | present | `Integer` (Kernel-Numbers) | — |
| `highBit` | present (L1a) | — | L1a |
| `lcm:` | present | `Integer` (Kernel-Numbers) | — |
| `noMask:` | present (L1a) | — | L1a |
| `odd` | present | `Number` (Kernel-Numbers) | — |
| `printStringRadix:` | present (L1a) | decision 2: ANSI answers the digits alone, Pharo and VisualWorks `'16rFF'` | L1a |
| `printOn:base:showRadix:` | present (L1a) | `printOn:base:` exists | L1a |

**5.6.6 `<scaledDecimal>`** — 1 message: 0 present, 0 different, 1 missing. Checked on
`ScaledDecimal`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `scale` | present (L1a2) | `ScaledDecimal` (Kernel-Numbers; decision 1, D175), with ANSI's `<number>` and the literal `1.50s2` | L1a2 |

**5.6.7 `<Float>`** — 14 messages: 7 present, 0 different, 7 missing. Checked on `Float`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `=` | present | the runtime, by exact value (§1.8.4): every NaN equals every NaN; `ieeeEquals:` is IEEE's | — |
| `arcCos` | present (L1a) | — | L1a |
| `arcSin` | present (L1a) | — | L1a |
| `arcTan` | present | `Float` (Kernel-Numbers) | — |
| `cos` | present | `Float` (Kernel-Numbers) | — |
| `degreesToRadians` | present (L1a) | — | L1a |
| `exp` | present | `Float` (Kernel-Numbers) | — |
| `floorLog:` | present (L1a) | — | L1a |
| `ln` | present | `Float` (Kernel-Numbers) | — |
| `log:` | present (L1a) | — | L1a |
| `printString` | present | `Object` (Kernel-Objects); the shortest round-trip form (row 10) | — |
| `radiansToDegrees` | present (L1a) | — | L1a |
| `sin` | present | `Float` (Kernel-Numbers) | — |
| `tan` | present (L1a) | — | L1a |

**5.6.8 `<floatCharacterization>`** — 12 messages: 2 present, 0 different, 10 missing. Checked on
`Float class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `denormalized` | present (L1a) | on `Float class` (binary64) | L1a |
| `e` | present | `Float class` (Kernel-Numbers); on `Float class`; ANSI's globals `FloatD`, `FloatE`, `FloatQ` do not exist (proposed row P7) | — |
| `emax` | present (L1a) | on `Float class` (binary64) | L1a |
| `emin` | present (L1a) | on `Float class` (binary64) | L1a |
| `epsilon` | present (L1a) | on `Float class` (binary64) | L1a |
| `fmax` | present (L1a) | on `Float class` (binary64) | L1a |
| `fmin` | present (L1a) | on `Float class` (binary64) | L1a |
| `fminDenormalized` | present (L1a) | on `Float class` (binary64) | L1a |
| `fminNormalized` | present (L1a) | on `Float class` (binary64) | L1a |
| `pi` | present | `Float class` (Kernel-Numbers); on `Float class`; ANSI's globals `FloatD`, `FloatE`, `FloatQ` do not exist (proposed row P7) | — |
| `precision` | present (L1a) | on `Float class` (binary64) | L1a |
| `radix` | present (L1a) | on `Float class` (binary64) | L1a |

**5.6.9 `<Fraction factory>`** — 1 message: 0 present, 1 different, 0 missing. Checked on
`Fraction class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `numerator:denominator:` | different | `Fraction class` (Kernel-Numbers); intentional (spec §1.5 over ANSI §5.6.9.1): `Fraction numerator: 3 denominator: 1` answers `(3/1)` and `Fraction numerator: 4 denominator: 2` answers `(2/1)`, lowest terms with denominator 1 permitted as a representation (F-34.3-189, F-34.3-200), where ANSI wants an `<integer>`; compatibility row 16's "normalises to the Integer" holds for `/` (`4 / 2` is 2) | — |

### Collection protocols (§5.7)

**5.7.1 `<collection>`** — 23 messages: 17 present, 0 different, 6 missing. Checked on `Array`,
`OrderedCollection`, `Set`, `Dictionary`, `String`, `Interval`, `ByteArray`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `allSatisfy:` | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `anySatisfy:` | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `asArray` | present | `Array`, `Collection`, `ValueSequence` (Kernel-Collections) | — |
| `asBag` | present (L1c) | with `Bag` | L1c |
| `asByteArray` | present (L1c) | on `String` and `ByteArray` only (Kernel-Text) | L1c |
| `asOrderedCollection` | present | `Collection`, `OrderedCollection`, `ValueSequence` (Kernel-Collections) | — |
| `asSet` | present | `Collection`, `Set`, `ValueSequence` (Kernel-Collections) | — |
| `asSortedCollection` | present (L1c) | with `SortedCollection` (D168, row 19) | L1c |
| `asSortedCollection:` | present (L1c) | with `SortedCollection` (D168, row 19) | L1c |
| `collect:` | present | `SequenceableCollection`, `OrderedCollection`, `Collection`, `Dictionary`, `ValueSequence` (Kernel-Collections); `String` (Kernel-Text); a `Dictionary` answered an `OrderedCollection` until slice WS-L1c, a dictionary with the same keys since (see `<abstractDictionary>`, decision 5) | — |
| `detect:` | present | `Iterable`, `ValueSequence` (Kernel-Collections); no match signals an `Error` | — |
| `detect:ifNone:` | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `do:` | present | `SequenceableCollection`, `OrderedCollection`, `Set`, `Dictionary`, `ValueSequence`, `Interval` (Kernel-Collections) | — |
| `do:separatedBy:` | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `includes:` | present | `SequenceableCollection`, `Set`, `Dictionary`, `ValueSequence` (Kernel-Collections) | — |
| `inject:into:` | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `isEmpty` | present | `Collection`, `ValueSequence` (Kernel-Collections) | — |
| `notEmpty` | present | `Collection`, `ValueSequence` (Kernel-Collections) | — |
| `occurrencesOf:` | present (L1c) | on `Collection` (Kernel-Collections); not on `String`, `Interval`, `ByteArray` | L1c |
| `rehash` | present (L1c) | a no-op but on the hashed collections | L1c |
| `reject:` | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `select:` | present | `SequenceableCollection`, `Collection`, `Dictionary`, `ValueSequence` (Kernel-Collections) | — |
| `size` | present | `ArrayedCollection`, `OrderedCollection`, `HashedCollection`, `Interval` (Kernel-Collections); `String`, `ByteArray` (Kernel-Text) | — |

**5.7.2 `<abstractDictionary>`** — 19 messages: 14 present, 2 different, 3 missing. Checked on
`Dictionary`, `IdentityDictionary`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `addAll:` | present (L1c) | `Collection` (Kernel-Collections); inherited `Collection >> addAll:` adds the argument's elements, a dictionary's values, so a dictionary argument fails; L1c's `Dictionary >> addAll:` stores its keys and values | L1c |
| `at:` | present | `Dictionary` (Kernel-Collections) | — |
| `at:ifAbsent:` | present | `Dictionary` (Kernel-Collections) | — |
| `at:ifAbsentPut:` | present | `Dictionary` (Kernel-Collections) | — |
| `at:put:` | present | `Dictionary` (Kernel-Collections) | — |
| `collect:` | present (L1c) | `Dictionary` (Kernel-Collections); answers an `OrderedCollection` of the results; ANSI and Pharo answer a dictionary with the same keys, VisualWorks a `Bag` (decision 5) | L1c |
| `includesKey:` | present | `Dictionary` (Kernel-Collections) | — |
| `keyAtValue:` | present (L1c) | — | L1c |
| `keyAtValue:ifAbsent:` | present | `Dictionary` (Kernel-Collections) | — |
| `keys` | present | `Dictionary` (Kernel-Collections); an `Array`, as Pharo | — |
| `keysAndValuesDo:` | present | `Dictionary` (Kernel-Collections) | — |
| `keysDo:` | present | `Dictionary` (Kernel-Collections) | — |
| `reject:` | present | `Iterable` (Kernel-Collections) | — |
| `removeAllKeys:` | present (L1c) | — | L1c |
| `removeAllKeys:ifAbsent:` | present (L1c) | — | L1c |
| `removeKey:` | present | `Dictionary` (Kernel-Collections) | — |
| `removeKey:ifAbsent:` | present | `Dictionary` (Kernel-Collections) | — |
| `select:` | present | `Dictionary` (Kernel-Collections) | — |
| `values` | present | `Dictionary` (Kernel-Collections) | — |

**5.7.3 `<Dictionary>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.7.4 `<IdentityDictionary>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.7.5 `<extensibleCollection>`** — 5 messages: 5 present, 0 different, 0 missing. Checked on
`OrderedCollection`, `Set`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `add:` | present | `OrderedCollection`, `Set` (Kernel-Collections) | — |
| `addAll:` | present | `Collection` (Kernel-Collections) | — |
| `remove:` | present | `Collection` (Kernel-Collections) | — |
| `remove:ifAbsent:` | present | `OrderedCollection`, `Set` (Kernel-Collections) | — |
| `removeAll:` | present | `Collection` (Kernel-Collections) | — |

**5.7.6 `<Bag>`** — 4 messages: 0 present, 0 different, 4 missing. Checked on `Bag`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `add:` | present (L1c) | no `Bag` (D168: the kernel) | L1c |
| `add:withOccurrences:` | present (L1c) | no `Bag` (D168: the kernel) | L1c |
| `addAll:` | present (L1c) | no `Bag` (D168: the kernel) | L1c |
| `collect:` | present (L1c) | no `Bag` (D168: the kernel) | L1c |

**5.7.7 `<Set>`** — 3 messages: 3 present, 0 different, 0 missing. Checked on `Set`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `add:` | present | `Set` (Kernel-Collections) | — |
| `addAll:` | present | `Collection` (Kernel-Collections) | — |
| `collect:` | present | `Collection` (Kernel-Collections) | — |

**5.7.8 `<sequencedReadableCollection>`** — 28 messages: 11 present, 0 different, 17 missing.
Checked on `Array`, `OrderedCollection`, `String`, `Interval`, `ByteArray`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `,` | present | `SequenceableCollection`, `OrderedCollection`, `ValueSequence` (Kernel-Collections) | — |
| `=` | present | `SequenceableCollection` (Kernel-Collections); same class and equal elements; `(1 to: 3) = #(1 2 3)` is false | — |
| `after:` | present (L1c) | — | L1c |
| `at:` | present | `Array`, `OrderedCollection`, `Interval` (Kernel-Collections); `String`, `ByteArray` (Kernel-Text) | — |
| `at:ifAbsent:` | present (L1c) | — | L1c |
| `before:` | present (L1c) | — | L1c |
| `copyFrom:to:` | present | `SequenceableCollection`, `OrderedCollection`, `ValueSequence` (Kernel-Collections) | — |
| `copyReplaceAll:with:` | present (L1c) | — | L1c |
| `copyReplaceFrom:to:with:` | present (L1c) | — | L1c |
| `copyReplaceFrom:to:withObject:` | present (L1c) | — | L1c |
| `copyReplacing:withObject:` | present (L1c) | — | L1c |
| `copyWith:` | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `copyWithout:` | present (L1c) | — | L1c |
| `do:` | present | `SequenceableCollection`, `OrderedCollection`, `ValueSequence`, `Interval` (Kernel-Collections) | — |
| `findFirst:` | present (L1c) | — | L1c |
| `findLast:` | present (L1c) | — | L1c |
| `first` | present | `SequenceableCollection`, `ValueSequence`, `Interval` (Kernel-Collections) | — |
| `from:to:do:` | present (L1c) | — | L1c |
| `from:to:keysAndValuesDo:` | present (L1c) | — | L1c |
| `indexOf:` | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `indexOf:ifAbsent:` | present (L1c) | on `SequenceableCollection` (Kernel-Collections); not on `String`, `Interval`, `ByteArray` | L1c |
| `indexOfSubCollection:startingAt:` | present (L1c) | `String >> indexOfSubstring:` exists | L1c |
| `indexOfSubCollection:startingAt:ifAbsent:` | present (L1c) | `String >> indexOfSubstring:` exists | L1c |
| `keysAndValuesDo:` | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `last` | present | `SequenceableCollection`, `ValueSequence`, `Interval` (Kernel-Collections) | — |
| `reverse` | present (L1c) | `reversed` exists under Pharo's name | L1c |
| `reverseDo:` | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `with:do:` | present (L1c) | on `SequenceableCollection` (Kernel-Collections); not on `String`, `Interval`, `ByteArray` | L1c |

**5.7.9 `<Interval>`** — 12 messages: 6 present, 0 different, 6 missing. Checked on `Interval`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `,` | present | `ValueSequence` (Kernel-Collections) | — |
| `collect:` | present | `ValueSequence` (Kernel-Collections) | — |
| `copyFrom:to:` | present | `ValueSequence` (Kernel-Collections) | — |
| `copyReplaceAll:with:` | present (L1c) | — | L1c |
| `copyReplaceFrom:to:with:` | present (L1c) | — | L1c |
| `copyReplaceFrom:to:withObject:` | present (L1c) | — | L1c |
| `copyReplacing:withObject:` | present (L1c) | — | L1c |
| `copyWith:` | present | `ValueSequence` (Kernel-Collections) | — |
| `copyWithout:` | present (L1c) | — | L1c |
| `reject:` | present | `ValueSequence` (Kernel-Collections) | — |
| `reverse` | present (L1c) | `reversed` exists | L1c |
| `select:` | present | `ValueSequence` (Kernel-Collections) | — |

**5.7.10 `<readableString>`** — 15 messages: 11 present, 0 different, 4 missing. Checked on
`String`, `Symbol`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `,` | present | `ValueSequence` (Kernel-Collections) | — |
| `<` | present | `String` (Kernel-Text); code-point order, case-sensitive: `'abc' < 'ABD'` is false; Pharo and VisualWorks ignore case (proposed row P2) | — |
| `<=` | present | `String` (Kernel-Text); code-point order, case-sensitive: `'abc' < 'ABD'` is false; Pharo and VisualWorks ignore case (proposed row P2) | — |
| `>` | present | `String` (Kernel-Text); code-point order, case-sensitive: `'abc' < 'ABD'` is false; Pharo and VisualWorks ignore case (proposed row P2) | — |
| `>=` | present | `String` (Kernel-Text); code-point order, case-sensitive: `'abc' < 'ABD'` is false; Pharo and VisualWorks ignore case (proposed row P2) | — |
| `asLowercase` | present | `String` (Kernel-Text); ASCII case; other code points unchanged (M10, D168) | — |
| `asString` | present | `String`, `Symbol` (Kernel-Text) | — |
| `asSymbol` | present | `String`, `Symbol` (Kernel-Text) | — |
| `asUppercase` | present | `String` (Kernel-Text); ASCII case; other code points unchanged (M10, D168) | — |
| `copyReplaceAll:with:` | present (L1c) | — | L1c |
| `copyReplaceFrom:to:with:` | present (L1c) | — | L1c |
| `copyReplacing:withObject:` | present (L1c) | — | L1c |
| `copyWith:` | present | `ValueSequence` (Kernel-Collections) | — |
| `sameAs:` | present | `String` (Kernel-Text); ASCII case; other code points unchanged (M10, D168) | — |
| `subStrings:` | present (L1c) | `substrings:` exists under Pharo's other spelling | L1c |

**5.7.11 `<symbol>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on `Symbol`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `asString` | present | `Symbol` (Kernel-Text) | — |
| `asSymbol` | present | `Symbol` (Kernel-Text) | — |

**5.7.12 `<sequencedCollection>`** — 6 messages: 0 present, 2 different, 4 missing. Checked on
`Array`, `OrderedCollection`, `String`, `ByteArray`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `at:put:` | different | `Array`, `OrderedCollection` (Kernel-Collections), `ByteBuffer` (Kernel-Text); a `String` is a value (row 1), and so is a `ByteArray` (proposed row P1) | — |
| `atAll:put:` | present (L1c) | for `Array` and `OrderedCollection`; the values refuse it (row 1, proposed row P1) | L1c |
| `atAllPut:` | present (L1c) | for `Array` and `OrderedCollection`; the values refuse it (row 1, proposed row P1) | L1c |
| `replaceFrom:to:with:` | present (L1c) | for `Array` and `OrderedCollection`; the values refuse it (row 1, proposed row P1) | L1c |
| `replaceFrom:to:with:startingAt:` | different | `SequenceableCollection` (Kernel-Collections) for `Array` and `OrderedCollection`; not on the values `String` (row 1) and `ByteArray` (proposed row P1); `ByteBuffer`'s is a primitive on TESSERA | — |
| `replaceFrom:to:withObject:` | present (L1c) | for `Array` and `OrderedCollection`; the values refuse it (row 1, proposed row P1) | L1c |

**5.7.13 `<String>`** — 1 message: 1 present, 0 different, 0 missing. Checked on `String`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `asString` | present | `String` (Kernel-Text) | — |

**5.7.14 `<Array>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.7.15 `<ByteArray>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.7.16 `<sequencedContractibleCollection>`** — 3 messages: 2 present, 0 different, 1 missing.
Checked on `OrderedCollection`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `removeAtIndex:` | present (L1c) | `removeIndex:` exists | L1c |
| `removeFirst` | present | `OrderedCollection` (Kernel-Collections); an empty collection signals an `Error` | — |
| `removeLast` | present | `OrderedCollection` (Kernel-Collections); an empty collection signals an `Error` | — |

**5.7.17 `<SortedCollection>`** — 11 messages: 0 present, 0 different, 11 missing. Checked on
`SortedCollection`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `,` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `add:` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `asSortedCollection` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `collect:` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `copyReplaceAll:with:` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `copyReplaceFrom:to:with:` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `copyReplaceFrom:to:withObject:` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `copyReplacing:withObject:` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `reverse` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `sortBlock` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |
| `sortBlock:` | present (L1c) | no `SortedCollection` (D168: the kernel; row 19) | L1c |

**5.7.18 `<OrderedCollection>`** — 13 messages: 4 present, 0 different, 9 missing. Checked on
`OrderedCollection`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `add:` | present | `OrderedCollection` (Kernel-Collections) | — |
| `add:after:` | present (L1c) | — | L1c |
| `add:afterIndex:` | present (L1c) | — | L1c |
| `add:before:` | present (L1c) | — | L1c |
| `add:beforeIndex:` | present | `OrderedCollection` (Kernel-Collections) | — |
| `addAll:after:` | present (L1c) | — | L1c |
| `addAll:afterIndex:` | present (L1c) | — | L1c |
| `addAll:before:` | present (L1c) | — | L1c |
| `addAll:beforeIndex:` | present (L1c) | — | L1c |
| `addAllFirst:` | present (L1c) | — | L1c |
| `addAllLast:` | present (L1c) | — | L1c |
| `addFirst:` | present | `OrderedCollection` (Kernel-Collections) | — |
| `addLast:` | present | `OrderedCollection` (Kernel-Collections) | — |

**5.7.19 `<Interval factory>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on
`Interval class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `from:to:` | present | `Interval class` (Kernel-Collections) | — |
| `from:to:by:` | present | `Interval class` (Kernel-Collections) | — |

**5.7.20 `<collection factory>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on
`Array class`, `OrderedCollection class`, `Set class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `ArrayedCollection class`, `OrderedCollection class`, `HashedCollection class` (Kernel-Collections) | — |
| `new:` | present | `ArrayedCollection class`, `OrderedCollection class`, `HashedCollection class` (Kernel-Collections) | — |

**5.7.21 `<Dictionary factory>`** — 3 messages: 2 present, 1 different, 0 missing. Checked on
`Dictionary class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `HashedCollection class` (Kernel-Collections) | — |
| `new:` | present | `HashedCollection class` (Kernel-Collections) | — |
| `withAll:` | present (L1c) | `Collection class` (Kernel-Collections); `Collection class >> withAll:` adds elements, so a dictionary argument fails (as `addAll:`) | L1c |

**5.7.22 `<IdentityDictionary factory>`** — 3 messages: 2 present, 1 different, 0 missing. Checked
on `IdentityDictionary class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `HashedCollection class` (Kernel-Collections) | — |
| `new:` | present | `HashedCollection class` (Kernel-Collections) | — |
| `withAll:` | present (L1c) | `Collection class` (Kernel-Collections); as `Dictionary`'s | L1c |

**5.7.23 `<initializableCollection factory>`** — 5 messages: 4 present, 0 different, 1 missing.
Checked on `Array class`, `OrderedCollection class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `with:` | present | `ArrayedCollection class`, `Collection class` (Kernel-Collections) | — |
| `with:with:` | present | `ArrayedCollection class`, `Collection class` (Kernel-Collections) | — |
| `with:with:with:` | present | `ArrayedCollection class`, `Collection class` (Kernel-Collections) | — |
| `with:with:with:with:` | present (L1c) | on `ArrayedCollection class` (Kernel-Collections); not on `OrderedCollection class` | L1c |
| `withAll:` | present | `ArrayedCollection class`, `Collection class` (Kernel-Collections) | — |

**5.7.24 `<Array factory>`** — 7 messages: 7 present, 0 different, 0 missing. Checked on
`Array class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `ArrayedCollection class` (Kernel-Collections) | — |
| `new:` | present | `ArrayedCollection class` (Kernel-Collections) | — |
| `with:` | present | `ArrayedCollection class` (Kernel-Collections) | — |
| `with:with:` | present | `ArrayedCollection class` (Kernel-Collections) | — |
| `with:with:with:` | present | `ArrayedCollection class` (Kernel-Collections) | — |
| `with:with:with:with:` | present | `ArrayedCollection class` (Kernel-Collections) | — |
| `withAll:` | present | `ArrayedCollection class` (Kernel-Collections) | — |

**5.7.25 `<Bag factory>`** — 7 messages: 0 present, 0 different, 7 missing. Checked on `Bag class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present (L1c) | no `Bag` (D168) | L1c |
| `new:` | present (L1c) | no `Bag` (D168) | L1c |
| `with:` | present (L1c) | no `Bag` (D168) | L1c |
| `with:with:` | present (L1c) | no `Bag` (D168) | L1c |
| `with:with:with:` | present (L1c) | no `Bag` (D168) | L1c |
| `with:with:with:with:` | present (L1c) | no `Bag` (D168) | L1c |
| `withAll:` | present (L1c) | no `Bag` (D168) | L1c |

**5.7.26 `<ByteArray factory>`** — 7 messages: 3 present, 0 different, 4 missing. Checked on
`ByteArray class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `ByteArray class` (Kernel-Text) | — |
| `new:` | present | `ByteArray class` (Kernel-Text); zero bytes, a value; `ByteBuffer new:` for writing (proposed row P1) | — |
| `with:` | present (L1c) | — | L1c |
| `with:with:` | present (L1c) | — | L1c |
| `with:with:with:` | present (L1c) | — | L1c |
| `with:with:with:with:` | present (L1c) | — | L1c |
| `withAll:` | present | `ByteArray class` (Kernel-Text) | — |

**5.7.27 `<OrderedCollection factory>`** — 7 messages: 6 present, 0 different, 1 missing. Checked on
`OrderedCollection class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `OrderedCollection class` (Kernel-Collections) | — |
| `new:` | present | `OrderedCollection class` (Kernel-Collections) | — |
| `with:` | present | `Collection class` (Kernel-Collections) | — |
| `with:with:` | present | `Collection class` (Kernel-Collections) | — |
| `with:with:with:` | present | `Collection class` (Kernel-Collections) | — |
| `with:with:with:with:` | present (L1c) | — | L1c |
| `withAll:` | present | `Collection class` (Kernel-Collections) | — |

**5.7.28 `<Set factory>`** — 7 messages: 6 present, 0 different, 1 missing. Checked on `Set class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `HashedCollection class` (Kernel-Collections) | — |
| `new:` | present | `HashedCollection class` (Kernel-Collections) | — |
| `with:` | present | `Collection class` (Kernel-Collections) | — |
| `with:with:` | present | `Collection class` (Kernel-Collections) | — |
| `with:with:with:` | present | `Collection class` (Kernel-Collections) | — |
| `with:with:with:with:` | present (L1c) | — | L1c |
| `withAll:` | present | `Collection class` (Kernel-Collections) | — |

**5.7.29 `<SortedCollection factory>`** — 8 messages: 0 present, 0 different, 8 missing. Checked on
`SortedCollection class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present (L1c) | no `SortedCollection` (D168) | L1c |
| `new:` | present (L1c) | no `SortedCollection` (D168) | L1c |
| `sortBlock:` | present (L1c) | no `SortedCollection` (D168) | L1c |
| `with:` | present (L1c) | no `SortedCollection` (D168) | L1c |
| `with:with:` | present (L1c) | no `SortedCollection` (D168) | L1c |
| `with:with:with:` | present (L1c) | no `SortedCollection` (D168) | L1c |
| `with:with:with:with:` | present (L1c) | no `SortedCollection` (D168) | L1c |
| `withAll:` | present (L1c) | no `SortedCollection` (D168) | L1c |

**5.7.30 `<String factory>`** — 7 messages: 3 present, 1 different, 3 missing. Checked on
`String class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `new` | present | `String class` (Kernel-Text) | — |
| `new:` | different | `Behavior` (Kernel-Objects); `String new: 3` answers `''`: a `String` is a value, built with a `StringBuilder` (row 1) | — |
| `with:` | present | `String class` (Kernel-Text) | — |
| `with:with:` | present (L1c) | — | L1c |
| `with:with:with:` | present (L1c) | — | L1c |
| `with:with:with:with:` | present (L1c) | — | L1c |
| `withAll:` | present | `String class` (Kernel-Text) | — |

### Date and time protocols (§5.8)

**5.8.1 `<DateAndTime>`** — 28 messages: 0 present, 0 different, 28 missing. Checked on
`DateAndTime`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `+` | missing | no `DateAndTime` (row 11) | L3 |
| `-` | missing | no `DateAndTime` (row 11) | L3 |
| `<` | missing | no `DateAndTime` (row 11) | L3 |
| `=` | missing | no `DateAndTime` (row 11) | L3 |
| `>` | missing | no `DateAndTime` (row 11) | L3 |
| `asLocal` | missing | no `DateAndTime` (row 11) | L3 |
| `asUTC` | missing | no `DateAndTime` (row 11) | L3 |
| `dayOfMonth` | missing | no `DateAndTime` (row 11) | L3 |
| `dayOfWeek` | missing | no `DateAndTime` (row 11) | L3 |
| `dayOfWeekAbbreviation` | missing | no `DateAndTime` (row 11) | L3 |
| `dayOfWeekName` | missing | no `DateAndTime` (row 11) | L3 |
| `dayOfYear` | missing | no `DateAndTime` (row 11) | L3 |
| `hour` | missing | no `DateAndTime` (row 11) | L3 |
| `hour12` | missing | no `DateAndTime` (row 11) | L3 |
| `hour24` | missing | no `DateAndTime` (row 11) | L3 |
| `isLeapYear` | missing | no `DateAndTime` (row 11) | L3 |
| `meridianAbbreviation` | missing | no `DateAndTime` (row 11) | L3 |
| `minute` | missing | no `DateAndTime` (row 11) | L3 |
| `month` | missing | no `DateAndTime` (row 11) | L3 |
| `monthAbbreviation` | missing | no `DateAndTime` (row 11) | L3 |
| `monthName` | missing | no `DateAndTime` (row 11) | L3 |
| `offset` | missing | no `DateAndTime` (row 11) | L3 |
| `offset:` | missing | no `DateAndTime` (row 11) | L3 |
| `printString` | missing | no `DateAndTime` (row 11) | L3 |
| `second` | missing | no `DateAndTime` (row 11) | L3 |
| `timeZoneAbbreviation` | missing | no `DateAndTime` (row 11) | L3 |
| `timeZoneName` | missing | no `DateAndTime` (row 11) | L3 |
| `year` | missing | no `DateAndTime` (row 11) | L3 |

**5.8.2 `<Duration>`** — 17 messages: 0 present, 0 different, 17 missing. Checked on `Duration`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `*` | missing | no `Duration` (row 11) | L3 |
| `+` | missing | no `Duration` (row 11) | L3 |
| `-` | missing | no `Duration` (row 11) | L3 |
| `/` | missing | no `Duration` (row 11) | L3 |
| `<` | missing | no `Duration` (row 11) | L3 |
| `=` | missing | no `Duration` (row 11) | L3 |
| `>` | missing | no `Duration` (row 11) | L3 |
| `asSeconds` | missing | no `Duration` (row 11) | L3 |
| `abs` | missing | no `Duration` (row 11) | L3 |
| `days` | missing | no `Duration` (row 11) | L3 |
| `hours` | missing | no `Duration` (row 11) | L3 |
| `minutes` | missing | no `Duration` (row 11) | L3 |
| `negated` | missing | no `Duration` (row 11) | L3 |
| `negative` | missing | no `Duration` (row 11) | L3 |
| `positive` | missing | no `Duration` (row 11) | L3 |
| `printString` | missing | no `Duration` (row 11) | L3 |
| `seconds` | missing | no `Duration` (row 11) | L3 |

**5.8.3 `<Duration factory>`** — 3 messages: 0 present, 0 different, 3 missing. Checked on
`Duration class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `days:hours:minutes:seconds:` | missing | no `Duration` (row 11) | L3 |
| `seconds:` | missing | no `Duration` (row 11) | L3 |
| `zero` | missing | no `Duration` (row 11) | L3 |

**5.8.4 `<DateAndTime factory>`** — 6 messages: 0 present, 0 different, 6 missing. Checked on
`DateAndTime class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `clockPrecision` | missing | no `DateAndTime` (row 11); the draft names its global `DateTime` | L3 |
| `year:month:day:hour:minute:second:` | missing | no `DateAndTime` (row 11); the draft names its global `DateTime` | L3 |
| `year:month:day:hour:minute:second:offset:` | missing | no `DateAndTime` (row 11); the draft names its global `DateTime` | L3 |
| `year:day:hour:minute:second:` | missing | no `DateAndTime` (row 11); the draft names its global `DateTime` | L3 |
| `year:day:hour:minute:second:offset:` | missing | no `DateAndTime` (row 11); the draft names its global `DateTime` | L3 |
| `now` | missing | no `DateAndTime` (row 11); the draft names its global `DateTime` | L3 |

### Stream protocols (§5.9)

**5.9.1 `<sequencedStream>`** — 7 messages: 6 present, 0 different, 1 missing. Checked on
`ReadStream`, `WriteStream`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `close` | present (L1c) | a no-op on the collection streams | L1c |
| `contents` | present | `PositionableStream`, `WriteStream` (Kernel-Text) | — |
| `isEmpty` | present | `PositionableStream` (Kernel-Text) | — |
| `position` | present | `PositionableStream` (Kernel-Text); zero-based, as ANSI | — |
| `position:` | present | `PositionableStream` (Kernel-Text) | — |
| `reset` | present | `PositionableStream` (Kernel-Text) | — |
| `setToEnd` | present | `PositionableStream` (Kernel-Text) | — |

**5.9.2 `<gettableStream>`** — 11 messages: 8 present, 0 different, 3 missing. Checked on
`ReadStream`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `atEnd` | present | `PositionableStream` (Kernel-Text) | — |
| `do:` | present | `Stream` (Kernel-Text); `ReadStream`; a `WriteStream` refuses it (row 23) | — |
| `next` | present | `ReadStream` (Kernel-Text); answers nil at the end (ANSI: undefined), as Pharo | — |
| `next:` | present | `ReadStream` (Kernel-Text) | — |
| `nextLine` | present (L1c) | — | L1c |
| `nextMatchFor:` | present (L1c) | — | L1c |
| `peek` | present | `ReadStream` (Kernel-Text) | — |
| `peekFor:` | present | `Stream` (Kernel-Text) | — |
| `skip:` | present | `PositionableStream` (Kernel-Text) | — |
| `skipTo:` | present (L1c) | — | L1c |
| `upTo:` | present | `ReadStream` (Kernel-Text) | — |

**5.9.3 `<collectionStream>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`ReadStream`, `WriteStream`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `contents` | present | `PositionableStream`, `WriteStream` (Kernel-Text) | — |

**5.9.4 `<puttableStream>`** — 6 messages: 5 present, 0 different, 1 missing. Checked on
`WriteStream`, `TranscriptStream`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `cr` | present | `WriteStream` (Kernel-Text); `TranscriptStream` (System); over identity sequences and `Transcript`; text goes to a `StringBuilder` (row 1, decision 6) | — |
| `flush` | present (L1c) | on `TranscriptStream` (System); a `WriteStream` lacks it (a no-op there) | L1c |
| `nextPut:` | present | `WriteStream` (Kernel-Text); `TranscriptStream` (System); over identity sequences and `Transcript`; text goes to a `StringBuilder` (row 1, decision 6) | — |
| `nextPutAll:` | present | `WriteStream` (Kernel-Text); `TranscriptStream` (System); over identity sequences and `Transcript`; text goes to a `StringBuilder` (row 1, decision 6) | — |
| `space` | present | `WriteStream` (Kernel-Text); `TranscriptStream` (System); over identity sequences and `Transcript`; text goes to a `StringBuilder` (row 1, decision 6) | — |
| `tab` | present | `WriteStream` (Kernel-Text); `TranscriptStream` (System); over identity sequences and `Transcript`; text goes to a `StringBuilder` (row 1, decision 6) | — |

**5.9.5 `<ReadStream>`** — 2 messages: 2 present, 0 different, 0 missing. Checked on `ReadStream`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `next:` | present | `ReadStream` (Kernel-Text) | — |
| `upTo:` | present | `ReadStream` (Kernel-Text) | — |

**5.9.6 `<WriteStream>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.9.7 `<ReadWriteStream>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.9.8 `<Transcript>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.9.9 `<ReadStream factory>`** — 1 message: 1 present, 0 different, 0 missing. Checked on
`ReadStream class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `on:` | present | `PositionableStream class` (Kernel-Text) | — |

**5.9.10 `<ReadWriteStream factory>`** — 1 message: 0 present, 0 different, 1 missing. Checked on
`ReadWriteStream class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `with:` | present (L1c) | for identity sequences; over a `String` decision 6 | L1c |

**5.9.11 `<WriteStream factory>`** — 1 message: 0 present, 0 different, 1 missing. Checked on
`WriteStream class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `with:` | present (L1c) | for identity sequences; over a `String` decision 6 | L1c |

### File stream protocols (§5.10)

**5.10.1 `<FileStream>`** — 4 messages: 0 present, 0 different, 4 missing. Checked on `FileStream`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `contents` | missing | no file stream; `SystemFile read:` and `write:contents:` (Web-Server) take whole files; on TESSERA `SystemData` (append, read at an offset, size, list, delete, replace, truncate) in one granted directory, no stream | L4 |
| `externalType` | missing | no file stream; `SystemFile read:` and `write:contents:` (Web-Server) take whole files; on TESSERA `SystemData` (append, read at an offset, size, list, delete, replace, truncate) in one granted directory, no stream | L4 |
| `isBinary` | missing | no file stream; `SystemFile read:` and `write:contents:` (Web-Server) take whole files; on TESSERA `SystemData` (append, read at an offset, size, list, delete, replace, truncate) in one granted directory, no stream | L4 |
| `isText` | missing | no file stream; `SystemFile read:` and `write:contents:` (Web-Server) take whole files; on TESSERA `SystemData` (append, read at an offset, size, list, delete, replace, truncate) in one granted directory, no stream | L4 |

**5.10.2 `<readFileStream>`** — 2 messages: 0 present, 0 different, 2 missing. Checked on
`FileStream`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `next:` | missing | as `<FileStream>` | L4 |
| `upTo:` | missing | as `<FileStream>` | L4 |

**5.10.3 `<writeFileStream>`** — 0 messages: 0 present, 0 different, 0 missing. Checked on —.

No messages of its own: it names the conforming class, whose messages are
counted in the protocols it conforms to.

**5.10.4 `<FileStream factory>`** — 5 messages: 0 present, 0 different, 5 missing. Checked on
`FileStream class`.

| Selector | Answer | Where, or how it differs | Slice |
|---|---|---|---|
| `read:` | missing | as `<FileStream>`; on TESSERA `SystemData read:from:count:`, `replace:bytes:`, `append:bytes:sync:` | L4 |
| `read:type:` | missing | as `<FileStream>`; on TESSERA `SystemData read:from:count:`, `replace:bytes:`, `append:bytes:sync:` | L4 |
| `write:` | missing | as `<FileStream>`; on TESSERA `SystemData read:from:count:`, `replace:bytes:`, `append:bytes:sync:` | L4 |
| `write:mode:` | missing | as `<FileStream>`; on TESSERA `SystemData read:from:count:`, `replace:bytes:`, `append:bytes:sync:` | L4 |
| `write:mode:check:type:` | missing | as `<FileStream>`; on TESSERA `SystemData read:from:count:`, `replace:bytes:`, `append:bytes:sync:` | L4 |

## 4. The everyday selectors of Pharo and VisualWorks

"Receiver" is what the selector was checked on; "Dialects" says which oracle has it ("VW" is
VisualWorks).

### Reflection

60 selectors: 40 present, 0 different, 20 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `instVarNamed:` | Object | Pharo | present (L1a) | `instVarAt:` and `allInstanceVariableNames` exist; a value refuses the store (row 7) | L1a |
| `instVarNamed:put:` | Object | Pharo | present (L1a) | `instVarAt:` and `allInstanceVariableNames` exist; a value refuses the store (row 7) | L1a |
| `instVarAt:` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `instVarAt:put:` | Object | Pharo VW | present | `Object` (Kernel-Objects); a completed value refuses it with `ImmutableError` (row 7) | — |
| `isString` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isSymbol` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isNumber` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isInteger` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isFloat` | SmallInteger, Object | Pharo VW | present (L1a) | on `Number` (Kernel-Numbers); `Object` lacks it | L1a |
| `isCollection` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isArray` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isCharacter` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isClass` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `isBlock` | Object | Pharo | present | `Object` (Kernel-Objects) | — |
| `isDictionary` | Object | Pharo | present (L1a) | — | L1a |
| `ifNil:` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `ifNotNil:` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `ifNil:ifNotNil:` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `ifNotNil:ifNil:` | Object | Pharo VW | present (L1a) | — | L1a |
| `isEmptyOrNil` | Object | Pharo | present (L1a) | on `UndefinedObject`, `Collection`, `ValueSequence`; `Object` lacks it | L1a |
| `value` | Object | Pharo | missing | Pharo's `Object >> value` (proposed row P8) | parcel |
| `->` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `halt` | Object | Pharo VW | missing | tools: the debugger's work (M10, "debugger edit and restart") | — |
| `inspect` | Object | Pharo VW | missing | tools: the debugger's work (M10, "debugger edit and restart") | — |
| `name` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `instVarNames` | Object class | Pharo VW | present (L1a) | `instanceVariableNames` exists | L1a |
| `allInstVarNames` | Object class | Pharo VW | present (L1a) | `allInstanceVariableNames` exists | L1a |
| `instSize` | Object class | Pharo VW | present (L1a) | — | L1a |
| `withAllSuperclasses` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `withAllSubclasses` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `selectors` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `allSelectors` | Object class | Pharo VW | present (L1a) | — | L1a |
| `includesSelector:` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `canUnderstand:` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `inheritsFrom:` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `includesBehavior:` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `compiledMethodAt:` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `>>` | Object class | Pharo | present | `Behavior` (Kernel-Objects) | — |
| `lookupSelector:` | Object class | Pharo VW | present | `Behavior` (Kernel-Objects) | — |
| `whichClassIncludesSelector:` | Object class | Pharo VW | present (L1a) | — | L1a |
| `sourceCodeAt:` | Object class | Pharo VW | present (L1a) | `CompiledMethod >> sourceCode` exists | L1a |
| `category` | Object class | Pharo VW | present | `ClassDescription` (Kernel-Objects) | — |
| `comment` | Object class | Pharo VW | present | `ClassDescription` (Kernel-Objects) | — |
| `classVarNames` | Object class | Pharo VW | present (L1a) | `classVariableNames` exists | L1a |
| `isMeta` | Object class | Pharo VW | present | `Class` (Kernel-Objects) | — |
| `instanceSide` | Object class | Pharo | present | `Class` (Kernel-Objects) | — |
| `classSide` | Object class | Pharo | present | `ClassDescription` (Kernel-Objects) | — |
| `theNonMetaClass` | Object class | Pharo | present (L1a) | `instanceSide` exists | L1a |
| `package` | Object class | Pharo | present | `ClassDescription` (Kernel-Objects) | — |
| `allInstances` | Object class | Pharo VW | missing | within what the caller may see (D168, §28.4) | L1b |
| `allInstancesDo:` | Object class | Pharo VW | missing | within what the caller may see (D168, §28.4) | L1b |
| `instanceCount` | Object class | Pharo | missing | within what the caller may see (D168, §28.4) | L1b |
| `at:` | SystemDictionary | Pharo VW | present | `SystemDictionary` (System) | — |
| `at:ifAbsent:` | SystemDictionary | Pharo VW | present | `SystemDictionary` (System) | — |
| `includesKey:` | SystemDictionary | Pharo VW | present | `SystemDictionary` (System) | — |
| `classNamed:` | SystemDictionary | Pharo | present | `SystemDictionary` (System) | — |
| `allClasses` | SystemDictionary | Pharo VW | present | `SystemDictionary` (System) | — |
| `selector` | CompiledMethod | Pharo VW | present | `CompiledMethod` (Kernel-Closures) | — |
| `methodClass` | CompiledMethod | Pharo VW | present | `CompiledMethod` (Kernel-Closures) | — |
| `sourceCode` | CompiledMethod | Pharo | present | `CompiledMethod` (Kernel-Closures) | — |

### Copying

4 selectors: 2 present, 0 different, 2 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `shallowCopy` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `postCopy` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `deepCopy` | Object | Pharo VW | present (L1a) | decision 3 | L1a |
| `veryDeepCopy` | Object | Pharo | missing | Pharo's; the kernel's `deepCopy` keeps sharing already (decision 3; proposed row P8) | parcel |

### Printing

15 selectors: 6 present, 1 different, 8 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `displayString` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `displayOn:` | Object | Pharo | present | `Object` (Kernel-Objects) | — |
| `displayNl` | Object | Pharo | present (L1a) | — | L1a |
| `storeString` | Object | Pharo VW | missing | ANSI leaves them out; the sources are Tonel (proposed row P8) | parcel |
| `storeOn:` | Object | Pharo VW | missing | ANSI leaves them out; the sources are Tonel (proposed row P8) | parcel |
| `printStringLimitedTo:` | Object | Pharo | present (L1a) | — | L1a |
| `asString` | Object | Pharo VW | present | `Object` (Kernel-Objects) | — |
| `printString:` | SmallInteger | Pharo VW | present | `Number` (Kernel-Numbers); `printString: base`, as both oracles (decision 2) | — |
| `printStringBase:` | SmallInteger | Pharo | present | `Number` (Kernel-Numbers) | — |
| `printStringRadix:` | SmallInteger | Pharo VW | present (L1a) | decision 2 | L1a |
| `printOn:base:` | SmallInteger | Pharo | present | `Integer` (Kernel-Numbers) | — |
| `printPaddedWith:to:` | SmallInteger | Pharo VW | present (L1a) | — | L1a |
| `printStringHex` | SmallInteger | Pharo | present (L1a) | — | L1a |
| `printShowingDecimalPlaces:` | Float | Pharo | present (L1a) | — | L1a |
| `printString:` | Float | Pharo | different | `Number` (Kernel-Numbers); base 10 only, else an `Error` (row 10) | — |

### Strings

41 selectors: 16 present, 2 different, 23 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `lines` | String | Pharo | present (L1c) | — | L1c |
| `substrings` | String | Pharo | present | `String` (Kernel-Text) | — |
| `substrings:` | String | Pharo | present | `String` (Kernel-Text) | — |
| `subStrings` | String | Pharo | present (L1c) | — | L1c |
| `tokensBasedOn:` | String | Pharo VW | present (L1c) | — | L1c |
| `trimmed` | String | Pharo | present | `String` (Kernel-Text) | — |
| `trimBoth` | String | Pharo | present (L1c) | — | L1c |
| `trimSeparators` | String | VW | present (L1c) | `trimmed` exists; ASCII separators until M10 | L1c |
| `includesSubstring:` | String | Pharo | present | `String` (Kernel-Text) | — |
| `includesSubstring:caseSensitive:` | String | Pharo | present (L1c) | — | L1c |
| `beginsWith:` | String | Pharo | present | `ValueSequence` (Kernel-Collections) | — |
| `endsWith:` | String | Pharo | present | `ValueSequence` (Kernel-Collections) | — |
| `startsWith:` | String | VW | present (L1c) | `beginsWith:` exists | L1c |
| `copyReplacing:with:` | String | Pharo | present (L1c) | — | L1c |
| `format:` | String | Pharo | present (L1c) | row 14 names it | L1c |
| `bindWith:` | String | VW | missing | VisualWorks' `<1p>` macros (proposed row P8) | parcel |
| `join:` | String | Pharo | present (L1c) | — | L1c |
| `capitalized` | String | Pharo | present (L1c) | — | L1c |
| `asNumber` | String | Pharo VW | present (L1c) | `String` (Kernel-Text); `self asInteger`: `'3.14' asNumber` answers 3 where both oracles answer 3.14; L1c reads every number literal (with L1a's `Number readFrom:`) | L1c |
| `asInteger` | String | Pharo VW | present | `String` (Kernel-Text); `'12ab' asInteger` answers 12; `'ab12' asInteger` answers nil where Pharo, which skips to the first digit, answers 12 | — |
| `utf8Encoded` | String | Pharo | present | `String` (Kernel-Text) | — |
| `utf8Decoded` | ByteArray | Pharo | present | `ByteArray` (Kernel-Text) | — |
| `match:` | String | Pharo VW | present (L1c) | — | L1c |
| `copyUpTo:` | String | Pharo VW | present (L1c) | — | L1c |
| `copyAfter:` | String | Pharo | present (L1c) | — | L1c |
| `copyUpToLast:` | String | Pharo | present (L1c) | — | L1c |
| `copyAfterLast:` | String | Pharo | present (L1c) | — | L1c |
| `padLeftTo:` | String | Pharo | present (L1c) | — | L1c |
| `compare:` | String | Pharo | different | `String` (Kernel-Text); answers -1, 0 or 1 by code point, case-sensitive; Pharo answers 1, 2 or 3 ignoring case (proposed row P2) | — |
| `new:withAll:` | String class | Pharo VW | present (L1c) | answers a value | L1c |
| `cr` | String class | Pharo VW | present | `String class` (Kernel-Text) | — |
| `lf` | String class | Pharo | present (L1c) | — | L1c |
| `crlf` | String class | Pharo | present (L1c) | — | L1c |
| `tab` | String class | Pharo VW | present | `String class` (Kernel-Text) | — |
| `space` | String class | Pharo VW | present | `String class` (Kernel-Text) | — |
| `streamContents:` | String class | Pharo | present (L1c) | decision 6 | L1c |
| `writeStream` | String | Pharo VW | present (L1c) | decision 6 | L1c |
| `isVowel` | Character | Pharo VW | present | `Character` (Kernel-Values) | — |
| `isSeparator` | Character | Pharo VW | present | `Character` (Kernel-Values) | — |
| `digitValue` | Character | Pharo VW | present | `Character` (Kernel-Values) | — |
| `value:` | Character class | Pharo VW | present | `Character class` (Kernel-Values) | — |

### Collections

64 selectors: 13 present, 2 different, 49 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `ifEmpty:` | OrderedCollection, String | Pharo | present (L1c) | row 14 names it | L1c |
| `ifNotEmpty:` | OrderedCollection, String | Pharo | present (L1c) | row 14 names it | L1c |
| `ifEmpty:ifNotEmpty:` | OrderedCollection, String | Pharo | present (L1c) | row 14 names it | L1c |
| `isNotEmpty` | OrderedCollection, String | Pharo | present (L1c) | — | L1c |
| `anyOne` | OrderedCollection, String | Pharo | present (L1c) | on `Collection` (Kernel-Collections); not on `String` | L1c |
| `sum` | OrderedCollection, Interval | Pharo | present (L1c) | row 14 names it | L1c |
| `sum:` | OrderedCollection, Interval | Pharo | present (L1c) | — | L1c |
| `detectSum:` | OrderedCollection, Interval | Pharo | present (L1c) | row 14 names it | L1c |
| `max` | OrderedCollection, Interval | Pharo | present (L1c) | row 14 names it | L1c |
| `min` | OrderedCollection, Interval | Pharo | present (L1c) | — | L1c |
| `detectMax:` | OrderedCollection, Interval | Pharo | present (L1c) | — | L1c |
| `detectMin:` | OrderedCollection, Interval | Pharo | present (L1c) | — | L1c |
| `average` | OrderedCollection, Interval | Pharo | present (L1c) | — | L1c |
| `fold:` | OrderedCollection, Interval | Pharo VW | present (L1c) | — | L1c |
| `reduce:` | OrderedCollection, Interval | Pharo | present (L1c) | — | L1c |
| `count:` | OrderedCollection, String | Pharo | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `noneSatisfy:` | OrderedCollection, String | Pharo | present | `Iterable`, `ValueSequence` (Kernel-Collections) | — |
| `collect:thenSelect:` | OrderedCollection, String | Pharo | present (L1c) | — | L1c |
| `select:thenCollect:` | OrderedCollection, String | Pharo | present (L1c) | — | L1c |
| `detect:ifFound:ifNone:` | OrderedCollection, String | Pharo | present (L1c) | — | L1c |
| `detect:ifFound:` | OrderedCollection, String | Pharo | present (L1c) | — | L1c |
| `flatCollect:` | OrderedCollection, Array | Pharo | present (L1c) | — | L1c |
| `flattened` | OrderedCollection, Array | Pharo | present (L1c) | — | L1c |
| `groupedBy:` | OrderedCollection, Array | Pharo | present (L1c) | — | L1c |
| `asDictionary` | OrderedCollection, Array | Pharo | present (L1c) | — | L1c |
| `sorted` | OrderedCollection, String | Pharo | present (L1c) | on `Collection` (Kernel-Collections); not on `String` | L1c |
| `sorted:` | OrderedCollection, String | Pharo | present (L1c) | on `SequenceableCollection` (Kernel-Collections); not on `String` | L1c |
| `sort` | Array, OrderedCollection | Pharo VW | different | nothing sorts in place: `sorted:` answers a new Array (row 19, the parcel's) | — |
| `sort:` | Array, OrderedCollection | Pharo VW | different | nothing sorts in place: `sorted:` answers a new Array (row 19, the parcel's) | — |
| `includesAll:` | OrderedCollection, String | Pharo | present (L1c) | — | L1c |
| `includesAny:` | OrderedCollection, String | Pharo | present (L1c) | — | L1c |
| `difference:` | Set, Array | Pharo | present (L1c) | — | L1c |
| `intersection:` | Set, Array | Pharo | present (L1c) | — | L1c |
| `union:` | Set, Array | Pharo | present (L1c) | — | L1c |
| `first:` | Array, String | Pharo VW | present (L1c) | — | L1c |
| `last:` | Array, String | Pharo VW | present (L1c) | — | L1c |
| `allButFirst` | Array, String | Pharo VW | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `allButLast` | Array, String | Pharo VW | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `allButFirst:` | Array, String | Pharo | present (L1c) | — | L1c |
| `atRandom` | Array, String | Pharo | present (L1a) | with `Random` (decision 4) | L1a |
| `shuffled` | Array, String | Pharo | present (L1a) | with `Random` (decision 4) | L1a |
| `doWithIndex:` | Array, String | Pharo VW | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `withIndexDo:` | Array, String | Pharo | present (L1c) | on `SequenceableCollection` (Kernel-Collections); not on `String` | L1c |
| `withIndexCollect:` | Array, String | Pharo | present (L1c) | — | L1c |
| `collectWithIndex:` | Array, String | Pharo | present (L1c) | — | L1c |
| `with:collect:` | Array, String | Pharo VW | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `pairsDo:` | Array, String | Pharo | present (L1c) | — | L1c |
| `reversed` | Array, String | Pharo | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `swap:with:` | Array, OrderedCollection | Pharo | present | `SequenceableCollection` (Kernel-Collections) | — |
| `removeFirst:` | OrderedCollection | Pharo VW | present (L1c) | — | L1c |
| `removeLast:` | OrderedCollection | Pharo VW | present (L1c) | — | L1c |
| `removeAll` | OrderedCollection | Pharo | present | `OrderedCollection` (Kernel-Collections) | — |
| `at:ifPresent:` | Dictionary | Pharo VW | present | `Dictionary` (Kernel-Collections) | — |
| `at:ifPresent:ifAbsent:` | Dictionary | Pharo | present (L1c) | — | L1c |
| `keysSortedSafely` | Dictionary | Pharo | present (L1c) | — | L1c |
| `associations` | Dictionary | Pharo VW | present | `Dictionary` (Kernel-Collections) | — |
| `associationsDo:` | Dictionary | Pharo VW | present | `Dictionary` (Kernel-Collections) | — |
| `valuesDo:` | Dictionary | Pharo | present | `Dictionary` (Kernel-Collections) | — |
| `keysAndValuesRemove:` | Dictionary | Pharo | present (L1c) | — | L1c |
| `newFrom:` | Dictionary class | Pharo | present (L1c) | — | L1c |
| `new:withAll:` | Array class | Pharo VW | present (L1c) | — | L1c |
| `push:` | Stack | Pharo | present (L1c) | no `Stack` (D168: the kernel) | L1c |
| `pop` | Stack | Pharo | present (L1c) | no `Stack` (D168: the kernel) | L1c |
| `top` | Stack | Pharo | present (L1c) | no `Stack` (D168: the kernel) | L1c |

### Numbers

20 selectors: 9 present, 0 different, 11 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `isPrime` | SmallInteger | Pharo | present (L1a) | — | L1a |
| `atRandom` | SmallInteger | Pharo | present (L1a) | with `Random` (decision 4) | L1a |
| `**` | SmallInteger | Pharo | present (L1a) | — | L1a |
| `log` | SmallInteger, Float | Pharo VW | present (L1a) | — | L1a |
| `isZero` | SmallInteger | Pharo | present | `Number` (Kernel-Numbers) | — |
| `<<` | SmallInteger | Pharo | present (L1a) | bit shifts | L1a |
| `>>` | SmallInteger | Pharo | present (L1a) | bit shifts | L1a |
| `isPowerOfTwo` | SmallInteger | Pharo | present | `Integer` (Kernel-Numbers) | — |
| `timesRepeat:` | SmallInteger | Pharo VW | present | `Integer` (Kernel-Numbers) | — |
| `asCharacter` | SmallInteger | Pharo VW | present | `Integer` (Kernel-Numbers) | — |
| `isNaN` | SmallInteger, Float | Pharo VW | present | `Number`, `Float` (Kernel-Numbers) | — |
| `isInfinite` | Float | Pharo VW | present | `Float` (Kernel-Numbers) | — |
| `infinity` | Float class | Pharo VW | present | `Float class` (Kernel-Numbers) | — |
| `nan` | Float class | Pharo VW | present | `Float class` (Kernel-Numbers) | — |
| `maxVal` | SmallInteger class | Pharo VW | present | `SmallInteger class` (Kernel-Numbers) | — |
| `readFrom:` | Number class | Pharo VW | present (L1a) | `String >> asNumber` exists but reads integers only | L1a |
| `readFrom:` | Integer class | Pharo VW | present (L1a) | `String >> asNumber` exists | L1a |
| `@` | SmallInteger | Pharo VW | present (L1a) | `Number >> @` refuses (`shouldNotImplement`): no `Point` (decision 7) | L1a |
| `x` | Point | Pharo VW | present (L1a) | no `Point` (decision 7) | L1a |
| `y` | Point | Pharo VW | present (L1a) | no `Point` (decision 7) | L1a |

### Streams

16 selectors: 11 present, 0 different, 5 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `readStream` | OrderedCollection, String | Pharo VW | present | `SequenceableCollection`, `ValueSequence` (Kernel-Collections) | — |
| `print:` | WriteStream | Pharo VW | present | `WriteStream` (Kernel-Text) | — |
| `<<` | WriteStream | Pharo | present | `WriteStream` (Kernel-Text) | — |
| `lf` | WriteStream | Pharo | present (L1c) | `StringBuilder >> lf` exists | L1c |
| `space:` | WriteStream | Pharo | present (L1c) | — | L1c |
| `tab:` | WriteStream | Pharo | present (L1c) | — | L1c |
| `upToEnd` | ReadStream | Pharo VW | present | `ReadStream` (Kernel-Text) | — |
| `upToAll:` | ReadStream | Pharo | present (L1c) | — | L1c |
| `skipSeparators` | ReadStream | Pharo VW | present | `Stream` (Kernel-Text) | — |
| `skip:` | ReadStream | Pharo VW | present | `PositionableStream` (Kernel-Text) | — |
| `on:` | ReadWriteStream class | Pharo VW | present | `ReadWriteStream class` (Kernel-Text); over an identity sequence; `ReadWriteStream on: String new` failed once written to until slice WS-L1c, and answers a `TextReadWriteStream` since, which reads back as Pharo's (decision 6 keeps the plain write streams' `StringBuilder`) | — |
| `show:` | TranscriptStream | Pharo VW | present | `TranscriptStream` (System) | — |
| `display:` | TranscriptStream | Pharo | present | `TranscriptStream` (System) | — |
| `print:` | TranscriptStream | Pharo VW | present | `TranscriptStream` (System) | — |
| `endEntry` | TranscriptStream | Pharo VW | present (L1c) | — | L1c |
| `contents` | StringBuilder | Pharo | present | `StringBuilder` (Kernel-Text); the text builder of row 1 | — |

### Assert

4 selectors: 0 present, 0 different, 4 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `assert:` | Object | Pharo VW | present (L1a) | on `TestCase` only (SUnit) | L1a |
| `assert:description:` | Object | Pharo | present (L1a) | on `TestCase` only (SUnit) | L1a |
| `assert` | BlockClosure | list | present (L1a) | the administrator's list (D168's survey) | L1a |
| `signal` | AssertionFailure | Pharo | present (L1a) | no `AssertionFailure`; SUnit's `TestFailure` exists | L1a |

### Random

5 selectors: 0 present, 0 different, 5 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `new` | Random class | Pharo VW | present (L1a) | row 12, decision 4 | L1a |
| `seed:` | Random class | Pharo | present (L1a) | row 12, decision 4 | L1a |
| `next` | Random | Pharo VW | present (L1a) | row 12, decision 4 | L1a |
| `nextInt:` | Random | Pharo | present (L1a) | row 12, decision 4 | L1a |
| `next:` | Random | Pharo | present (L1a) | row 12, decision 4 | L1a |

### Date and time

16 selectors: 0 present, 0 different, 16 missing.

| Selector | Receiver | Dialects | Answer | Where, or how it differs | Slice |
|---|---|---|---|---|---|
| `today` | Date class | Pharo VW | missing | row 11 | L3 |
| `year:month:day:` | Date class | Pharo VW | missing | row 11 | L3 |
| `readFrom:` | Date class | Pharo VW | missing | row 11 | L3 |
| `now` | Time class | Pharo VW | missing | row 11 | L3 |
| `millisecondsToRun:` | Time class | Pharo VW | missing | row 11 | L3 |
| `millisecondClockValue` | Time class | Pharo VW | missing | row 11; on TESSERA `SystemClock continuousMicros` too | L3 |
| `now` | DateAndTime class | Pharo | missing | row 11 | L3 |
| `fromString:` | DateAndTime class | Pharo | missing | row 11 | L3 |
| `addDays:` | Date | Pharo VW | missing | row 11 | L3 |
| `daysInMonth` | Date | Pharo VW | missing | row 11 | L3 |
| `asDate` | DateAndTime | Pharo | missing | row 11 | L3 |
| `asTime` | DateAndTime | Pharo | missing | row 11 | L3 |
| `milliseconds:` | Duration class | Pharo | missing | row 11 | L3 |
| `minutes:` | Duration class | Pharo | missing | row 11 | L3 |
| `seconds` | SmallInteger | Pharo | missing | row 11 | L3 |
| `milliSeconds` | SmallInteger | Pharo | missing | row 11 | L3 |

## 5. What the TESSERA branch already brings

The TESSERA branch (at 008bc3f5, 0df285ad merged) changes 55 files under `corpus/`. Most of it is
its own subject (stand-ins for remote objects, the transaction's step limits and read and write
records, clean blocks); what meets this audit:

| On TESSERA | Where | Meets |
|---|---|---|
| `SystemData`: `append:bytes:sync:`, `read:from:count:`, `sizeOf:`, `list:`, `delete:`, `replace:bytes:`, `truncate:to:`, `isGranted`, in one sandboxed data directory the host grants | Web-Server | the file protocols (§5.10): no stream, but the primitives L4 builds its streams on |
| `NetSocket class >> connectToPort:timeoutMillis:`, outgoing connections, and `connectToAddress:port:timeoutMillis:` with the forms that begin one and do not wait (`NetConnectTest`) | Web-Server | L5's network client |
| `SystemClock class >> continuousMicros`, a clock that counts through the machine's sleep | Web-Server | L3: `Time millisecondClockValue`, `millisecondsToRun:` and `DateAndTime clockPrecision` may read it where `monotonicMillis` stops while the machine sleeps |
| `Sha384 class >> digest:`, `hexDigest:` | Kernel-Text | L6's encodings, beside `Sha1` |
| `Float >> ieeeBytes`, `Float class >> fromIeeeBytes:` | Kernel-Numbers | not ANSI; `<floatCharacterization>` (L1a) may use them for `fmin` and `fminDenormalized` |
| `ByteArray >> copyFrom:to:` and `ByteBuffer >> replaceFrom:to:with:startingAt:` as primitives | Kernel-Text | `<sequencedReadableCollection>`'s `copyFrom:to:` (present already) and `<sequencedCollection>`'s `replaceFrom:to:with:startingAt:` on the mutable bytes |

No row of section 3 or 4 is **present on TESSERA** and missing on main: the branch adds no ANSI or
everyday selector. The tables mark the rows it touches ("on TESSERA").

## 6. Defects and differences found on the way

Behaviours the evaluations showed, beyond a missing name. The defects are L1's to fix:

1. **`Float >> integerPart` answers an `Integer`** (`3.5 integerPart` is 3); ANSI, Pharo and
   VisualWorks answer 3.0. L1a aligns it.
2. **`ZeroDivide` is not resumable** (`[1/0] on: ZeroDivide do: [:e | e resume: 5]` fails), as it
   inherits `Error >> isResumable`; ANSI's `<ZeroDivide>` and Pharo's `ArithmeticError` answer true.
   L1a aligns it after checking it against Level 0: §25.4 lets the runtime treat a resumable
   signal as a barrier, so making a frequent exception resumable may cost speculation.
3. **`Exception >> description` answers the class's name and ignores the signaler's text**
   (`[Error signal: '3'] on: Error do: [:e | e description]` is `#Error`). ANSI only recommends
   the text: it "should be incorporated" (§5.5.1.2). L1a aligns it, reading the text field itself,
   since `messageText` falls back to `description` (proposed row P5) and would recurse; the
   subclasses that override `description` (`ZeroDivide`, `KeyNotFound`, `SubscriptOutOfBounds`,
   `MessageNotUnderstood`, `CompileError`, `VerifyError`, `TransactionFailure`,
   `CodeChangeRefused`, `IndependentFailure`, `ProducerCancelled`, `ActorFailureReport`) keep
   their own texts or are aligned with it.
4. **`//`, `\\`, `quo:` and `rem:` by a float zero raise a plain `Error`** (`1.0 // 0` and
   `1 rem: 0.0` fail with `cannot truncate Infinity`): they divide, then truncate the infinity.
   ANSI lets a float division by zero signal `ZeroDivide` or answer a continuation value
   (§5.6.2.5, §5.6.2.9, §5.6.2.26, §5.6.2.30); `/` answers the infinity or NaN, the continuation
   value, and integers and fractions signal `ZeroDivide`. L1a signals `ZeroDivide`, as Pharo and
   VisualWorks do.
5. **`Dictionary >> addAll:` and `Dictionary class >> withAll:` fail on a dictionary argument**:
   inherited `Collection >> addAll:` adds the argument's elements, a dictionary's values, and
   `Dictionary >> add:` wants an `Association`. ANSI's `addAll:` takes a dictionary. L1c.
6. **`Dictionary >> collect:` answers an `OrderedCollection`.** ANSI and Pharo answer a dictionary
   with the same keys, VisualWorks a `Bag` (decision 5).
7. **`WriteStream on: StringBuilder new` fails** (`StringBuilder` does not understand
   `replaceFrom:to:with:startingAt:` when the stream grows), and so do `WriteStream on: String new`
   and `ReadWriteStream on: String new` once written to. Compatibility row 1 names
   `WriteStream on: StringBuilder new` as the way to build text; the way that works is the
   `StringBuilder` itself, which has the puttable protocol (`nextPutAll:`, `nextPut:`, `print:`,
   `cr`, `tab`, `space`, `contents`). Decision 6 settles what classic text-stream code meets;
   row 1's text is corrected with it (L1c).
8. **`printString:` is not missing**, as the survey before D168 had it:
   `Number >> printString: base` and `printStringBase:` exist, with the meaning both oracles give
   `printString:` (`255 printString: 16` is `'FF'`); floats print in base 10 only. What is missing
   is `printPaddedWith:to:`, `printStringRadix:` and ANSI's `printOn:base:showRadix:`
   (decision 2).
9. **String order is by code point and case-sensitive**: `'abc' < 'ABD'` is false, and
   `'abc' compare: 'ABD'` answers 1 (of -1, 0, 1). ANSI leaves the collation to the
   implementation; Pharo and VisualWorks compare ignoring case, and Pharo's `compare:` answers 1,
   2 or 3 (proposed row P2).
10. **`String >> asNumber` reads integers only**: it is `self asInteger`, so `'3.14' asNumber`
    answers 3 where both oracles answer 3.14. L1c reads every number literal, with L1a's
    `Number readFrom:`.
11. **`SystemEntropy` and `SystemClock` live in `Web-Server`**, where `Random` (L1a) and the date
    and time classes (L3) should not depend on them. TESSERA changes `SystemClock`'s class file,
    `Web-Server`'s package comment and its `PRIMITIVES.md`: `SystemClock` moves after TESSERA's
    merge (section 7), `SystemEntropy` in L1a.

## 7. The scope per slice

Everything lands in the boot image (parcels are M10's). D168's rules hold for every slice:
`SortedCollection`, `Bag` and `Stack` go into the kernel; whatever enumerates or reflects answers
only what the caller may see — its own region, region 0 and the shared regions, never another
process's owned objects or a provisional allocation (§28.4) —; files and the network only what the
host grants. Each slice reports the image's growth and the check's added time, and adds its
compatibility rows. The lists below are each slice's exact selectors; "(fix)" marks a present
selector whose behaviour changes.

TESSERA changes `Web-Server`'s `SystemClock` and `NetSocket` class files, its package comment and
its `PRIMITIVES.md`. A class moved out of `Web-Server` before the branch's merge conflicts with
it: `SystemClock` stays where it is until then and moves with L4 and L5; the moves of
`SystemEntropy` (L1a) and of the encodings (L6) touch only the package comment and the
primitives' list, small conflicts for whichever of the two merges second.

### L1a: objects, reflection, exceptions, numbers, printing, assertions, `Random` (M)

Classes added: **`Random`** (decision 4), **`AssertionFailure`** (an `Error`), **`ScaledDecimal`**
(decision 1) and **`Point`** (decision 7). `SystemEntropy` moves from `Web-Server` into the kernel
package that holds `Random`. L1a also touches `SequenceableCollection` and `ValueSequence`
(`Kernel-Collections`) for `atRandom` and `shuffled`, which L1c changes too (decision 8).

**Status (slice WS-L1a).** The table below is in, its rows above marked "present (L1a)", except
`ScaledDecimal`, its literal and `asScaledDecimal:`, deferred to a follow-up slice: the equality of
a `ScaledDecimal` with the other numbers is the administrator's question. Where the slice differs
from the table: `SystemEntropy` stays in `Web-Server`, whose lines naming it the TESSERA branch
rewrites, and `Random` binds `entropyBytes` itself (`corpus/PRIMITIVES.md`); `Exception >> tag:`
keeps the tag in a table of the current process's, not in a new slot (the failure records read the
exception's slots by position); `isNested` reads the enclosing handlers through a primitive of its
own (`exceptionEnclosingSelectors`), `deepCopy` the caller's ownership through `objectIsOwned`
(since slice WS-K73 what the caller holds as its own; since slice WS-K75, D180, whether an object
is of a region, through `objectIsInRegion` in that primitive's row);
`resignalAs:` unwinds through a resumption that evaluates a block in the handler's place
(`exceptionResumeEvaluating`); `tag:` refuses on the three exceptions that answer a tag of their
own (`TransactionFailure`, `IndependentFailure`, `CodeChangeRefused`); the hashed collections,
the weak ones included, deep-copy by adding their members' copies afresh.

**Status (slice WS-L1a2).** `ScaledDecimal`, its literal and `asScaledDecimal:` are in, rows
marked "present (L1a2)", after the administrator's decision D175: a fourth representation of the
baseline numeric domain, equal, hashed and ordered by its exact value whatever its scale (spec
§1.8.4, revised; F-34.3-231 to F-34.3-233). Where the slice differs from the table and the
oracles (compatibility row 50): the value is the exact fraction and the scale governs printing
only (the administrator's decision D176); every arithmetic operation keeps the larger scale, `*`
too (Pharo's sums the scales); a literal's scale is the greater of the written one and its
fraction digits, ManyTalk's choice (D176) so that every literal's printString reads back (`1.234s2`
has the scale 3, `1.5s0` the scale 1, `3.14159s2` the scale 5; Pharo's keeps the written one); a
`Fraction` operand gives a `ScaledDecimal`, as Pharo's (ANSI's table gives a `<Fraction>`);
`asScaledDecimal:` keeps the exact value, as Pharo's and VisualWorks' (ANSI rounds to the scale).
So `(1/3 asScaledDecimal: 2) = 0.33s2` and `(0.1 asScaledDecimal: 2) = 0.10s2` are false though
each pair prints the same, a hashed collection can hold keys that print alike, the printString of a
value finer than its scale does not read back equal, and `roundTo:` gives the value exact at the
scale. A scale is at most 1000 (`ScaledDecimal maxScale`). A literal written with a radix
(`16r1Fs2`) or with a greater scale (`1s1001`) is refused by both compilers; no literal has both a
scale and an exponent, so `1.5e2s2` is the Float `1.5e2` sent `s2`, as in ANSI's grammar and Pharo.
No runtime layout changed: the class has no well-known position; a loaded image finds it by class,
the one class besides the other numeric ones whose descriptor declares `#numeric`, and refuses an
image with two.

| Class | Selectors |
|---|---|
| `Object` | `assert:`, `assert:description:`, `deepCopy` (decision 3), `instVarNamed:`, `instVarNamed:put:`, `isFloat`, `isDictionary`, `isEmptyOrNil`, `ifNotNil:ifNil:`, `displayNl`, `printStringLimitedTo:` |
| `Behavior`, `ClassDescription` | `allSuperclasses`, `instVarNames`, `allInstVarNames`, `instSize`, `allSelectors`, `whichClassIncludesSelector:`, `sourceCodeAt:`, `classVarNames`, `theNonMetaClass` — class metadata, region 0's, which every caller may see |
| `BlockClosure` | `argumentCount`, `assert` |
| `Character` | `isAlphaNumeric` (ASCII until M10) |
| `Exception` and its subclasses | `tag`, `tag:`, `isNested`, `resignalAs:`, `description` (fix: with the signaler's text, read from the text field, since `messageText` falls back to `description`; the eleven subclasses that override `description` checked with it); `ZeroDivide >> isResumable` (fix: true, once checked against Level 0, where §25.4 lets a resumable signal be a barrier) |
| `Number` | `asFloatD`, `asFloatE`, `asFloatQ`, `asFraction`, `asScaledDecimal:`, `raisedToInteger:`, `reciprocal`, `roundTo:`, `truncateTo:`, `**`, `log`, `log:`, `printShowingDecimalPlaces:`, `integerPart` (fix: a `Float` answers a `Float`), `//`, `\\`, `quo:`, `rem:` (fix: `ZeroDivide` for a float zero divisor), `@` (decision 7) |
| `Integer` | `numerator`, `denominator`, `allMask:`, `anyMask:`, `noMask:`, `bitAt:put:`, `highBit`, `isPrime`, `atRandom`, `<<`, `>>`, `printStringRadix:`, `printOn:base:showRadix:`, `printPaddedWith:to:`, `printStringHex` (decision 2) |
| `Float` | `arcCos`, `arcSin`, `tan`, `degreesToRadians`, `radiansToDegrees`, `floorLog:` |
| `Float class` | `denormalized`, `emax`, `emin`, `epsilon`, `fmax`, `fmin`, `fminDenormalized`, `fminNormalized`, `precision`, `radix` (binary64's; `e` and `pi` exist) |
| `Number class`, `Integer class` | `readFrom:` (a string or a read stream) |
| `ScaledDecimal` | ANSI's `<scaledDecimal>` (`scale`) and `<number>`, its literal `1.50s2` (decision 1; slice WS-L1a2, D175) |
| `Random` | `Random class >> new`, `seed:`; `next`, `nextInt:`, `next:`; `SequenceableCollection` and `ValueSequence` `atRandom`, `shuffled` (decision 4) |
| `Point` | `x`, `y`, `+`, `-`, `*`, `/`, `=`, `hash`, `printOn:` (`3@4`), `dist:` (decision 7) |

### L1c: collections, strings, streams (M)

Classes added: **`Bag`**, **`SortedCollection`** and **`Stack`**, owned identity collections in
`Kernel-Collections` (D168; row 19 changes).

**Status (slice WS-L1c).** The table below is in, its rows above marked "present (L1c)", with the
fixes of section 6 (items 5, 6, 7 and 10) and decisions 5 and 6, and slice WS-K68 (`String >> ,`
through the builder's primitives in a constant number of steps, `ByteArray >> ,` through a
`ByteBuffer`, 16 steps a byte until TESSERA's copy primitives). Where the slice differs from the
table or adds to it: `Stack >> add:` puts an element at the bottom (Pharo's `Stack` is a
`LinkedList`), so that `withAll:` and `collect:` keep the order `do:` supplies, top first;
`SortedCollection >> select:`, `copyFrom:to:`, `copyWith:`, `first:` and the like keep the sort
block too, and `with:collect:`, `withIndexCollect:`, `flatCollect:` and `shuffled` answer an
`OrderedCollection`, as `collect:` does; `intersection:` and `union:` answer each element once, in
the receiver's order and then the argument's, in a collection of the receiver's species;
`flattened` answers an `Array`; `Dictionary >> flatCollect:`, `groupedBy:` and `union:` work on
the values, answering Arrays, while `intersection:` and `difference:` filter the entries,
answering dictionaries, and so do `WeakIdentityKeyDictionary`'s;
`SharedDictionary >> collect:` answers an owned dictionary with the same keys, as `Dictionary`'s;
equal elements of a `Bag` are occurrences of the first added. Decision 6 holds for the plain write
streams; `ReadWriteStream on:` and `with:` a `String` answer a `TextReadWriteStream`, an owned
stream over the characters that reads back as Pharo's does (the seed kept, `reset` reading from
the start, `contents` a `String`), and refuse a `StringBuilder`, which cannot. `'1.50s2' asNumber`
answers the `ScaledDecimal` `1.50s2` since slice WS-L1a2 (`Number class >> readFrom:`).

| Class | Selectors |
|---|---|
| `Bag` | ANSI's `<Bag>` and `<Bag factory>`: `add:`, `add:withOccurrences:`, `addAll:`, `collect:` (a `Bag`), `occurrencesOf:`, `remove:ifAbsent:`, `do:`, `size`; `new`, `new:`, `with:` to `with:with:with:with:`, `withAll:` |
| `SortedCollection` | ANSI's `<SortedCollection>` and its factory: `sortBlock`, `sortBlock:`, `add:`, `,`, `collect:` (not sorted), `reverse` (not sorted), the four `copyReplace…` refinements, `asSortedCollection`, `first`, `last`, `removeFirst`, `removeLast`, `indexOf:`; `SortedCollection class >> sortBlock:`, `new`, `new:`, `with:` to `with:with:with:with:`, `withAll:`; `at:put:`, `addFirst:` and `addLast:` refused |
| `Stack` | `push:`, `pop`, `top`, `isEmpty`, `size` (Pharo's) |
| `Collection` (and `ValueSequence` where the sequences lack it) | `asBag`, `asByteArray`, `asSortedCollection`, `asSortedCollection:`, `occurrencesOf:`, `rehash`, `anyOne`, `sorted`, `sorted:`, `ifEmpty:`, `ifNotEmpty:`, `ifEmpty:ifNotEmpty:`, `isNotEmpty`, `sum`, `sum:`, `detectSum:`, `max`, `min`, `detectMax:`, `detectMin:`, `average`, `fold:`, `reduce:`, `collect:thenSelect:`, `select:thenCollect:`, `detect:ifFound:`, `detect:ifFound:ifNone:`, `flatCollect:`, `flattened`, `groupedBy:`, `asDictionary`, `includesAll:`, `includesAny:`, `difference:`, `intersection:`, `union:` |
| `SequenceableCollection` and `ValueSequence` | `after:`, `before:`, `at:ifAbsent:`, `copyReplaceAll:with:`, `copyReplaceFrom:to:with:`, `copyReplaceFrom:to:withObject:`, `copyReplacing:withObject:`, `copyReplacing:with:`, `copyWithout:`, `findFirst:`, `findLast:`, `from:to:do:`, `from:to:keysAndValuesDo:`, `indexOf:ifAbsent:`, `indexOfSubCollection:startingAt:`, `indexOfSubCollection:startingAt:ifAbsent:`, `reverse`, `with:do:`, `withIndexDo:`, `withIndexCollect:`, `collectWithIndex:`, `pairsDo:`, `first:`, `last:`, `allButFirst:`, `allButLast:`, `copyUpTo:`, `copyAfter:`, `copyUpToLast:`, `copyAfterLast:` |
| `Array`, `OrderedCollection` | `atAll:put:`, `atAllPut:`, `replaceFrom:to:with:`, `replaceFrom:to:withObject:` |
| `OrderedCollection` | `add:after:`, `add:afterIndex:`, `add:before:`, `addAll:after:`, `addAll:afterIndex:`, `addAll:before:`, `addAll:beforeIndex:`, `addAllFirst:`, `addAllLast:`, `removeAtIndex:`, `removeFirst:`, `removeLast:` |
| `Dictionary` | `addAll:` (fix: a dictionary argument), `collect:` (fix, decision 5), `keyAtValue:`, `removeAllKeys:`, `removeAllKeys:ifAbsent:`, `at:ifPresent:ifAbsent:`, `keysSortedSafely`, `keysAndValuesRemove:`; `Dictionary class >> withAll:` (fix), `newFrom:` |
| Collection classes | `Collection class >> with:with:with:with:`; `ByteArray class >> with:` to `with:with:with:with:`; `String class >> with:with:` to `with:with:with:with:`; `Array class`, `String class >> new:withAll:` |
| `String` | `asNumber` (fix: every number literal), `between:and:`, `max:`, `min:`, `subStrings:`, `subStrings`, `lines`, `tokensBasedOn:`, `trimBoth`, `trimSeparators`, `includesSubstring:caseSensitive:`, `startsWith:`, `format:`, `join:`, `capitalized`, `match:`, `padLeftTo:`, `writeStream` (decision 6); `String class >> lf`, `crlf`, `streamContents:` (decision 6) |
| Streams | `PositionableStream >> close`; `Stream >> nextLine`, `nextMatchFor:`, `skipTo:`, `upToAll:`; `WriteStream >> flush`, `lf`, `space:`, `tab:`; `WriteStream class >> with:`, `ReadWriteStream class >> with:`; `TranscriptStream >> endEntry`; text over a `String` (decision 6) |

L2's string selectors that need no Unicode data (`trimSeparators`, `copyReplaceAll:with:`,
`format:`, splitting) are here; L2's Unicode part is M10's (below).

### L1b: `allInstances` within what the caller may see (S to M)

`Behavior >> allInstances`, `allInstancesDo:` and `instanceCount` (Pharo's), each answering only
the caller's own region's, region 0's and the shared regions' instances, never another process's
owned objects or a provisional allocation (§28.4, D168), in a stop. A short ADR first, then a
heap-walk primitive. No class added.

### L3: date and time as values (M)

Classes added: **`Date`**, **`Time`**, **`DateAndTime`** and **`Duration`**, values (row 11), UTC
with fixed offsets, ISO 8601 printing and parsing, the host's local offset by one primitive, the
IANA database deferred. `SystemClock` stays in `Web-Server`, whose class file TESSERA changes, and
moves into a kernel package after the branch's merge, with L4 and L5; until then L3's classes read
the clocks through the primitives `SystemClock` binds (`clockWallMillis`,
`clockMonotonicMillis`), so that no kernel package requires `Web-Server`.

- ANSI's §5.8 whole: `<DateAndTime>`'s 28 messages (`+`, `-`, `<`, `=`, `>`, `asLocal`, `asUTC`,
  `dayOfMonth`, `dayOfWeek`, `dayOfWeekAbbreviation`, `dayOfWeekName`, `dayOfYear`, `hour`,
  `hour12`, `hour24`, `isLeapYear`, `meridianAbbreviation`, `minute`, `month`,
  `monthAbbreviation`, `monthName`, `offset`, `offset:`, `printString`, `second`,
  `timeZoneAbbreviation`, `timeZoneName`, `year`), `<Duration>`'s 17 (`*`, `+`, `-`, `/`, `<`,
  `=`, `>`, `asSeconds`, `abs`, `days`, `hours`, `minutes`, `negated`, `negative`, `positive`,
  `printString`, `seconds`), `<Duration factory>`'s 3 (`days:hours:minutes:seconds:`, `seconds:`,
  `zero`) and `<DateAndTime factory>`'s 6 (`clockPrecision`,
  `year:month:day:hour:minute:second:`, `year:month:day:hour:minute:second:offset:`,
  `year:day:hour:minute:second:`, `year:day:hour:minute:second:offset:`, `now`). The draft names
  the factory's global `DateTime`; the class is `DateAndTime`, the standard's and both oracles'
  name.
- The everyday ones: `Date class >> today`, `year:month:day:`, `readFrom:`; `Time class >> now`,
  `millisecondsToRun:`, `millisecondClockValue`; `DateAndTime class >> fromString:`;
  `Date >> addDays:`, `daysInMonth`; `DateAndTime >> asDate`, `asTime`;
  `Duration class >> milliseconds:`, `minutes:`; `Number >> seconds`, `milliSeconds`.
- Without the IANA database, `timeZoneName` and `timeZoneAbbreviation` name the offset
  (`UTC+01:00`).

### L6: encodings and Markdown (S to M)

No ANSI or everyday selector. `Json` (`parse:`, `render:`), `Base64` (`encode:`, `decode:`), `Hex`
(`encode:`) and `Sha1` (`digest:`, `hexDigest:`) move from `Web-Server` into a library package
under their names, `Sha384` (TESSERA's) with them after the branch's merge; a Markdown reader
(CommonMark's core) to a document tree and HTML. Their senders in `Web-Server` and the web tools
follow the move.

### After TESSERA's merge: L4 files and L5 the network client

- **L4 (M to L):** an ADR first. ANSI's §5.10 whole (11 entries): `<FileStream>`'s `contents`,
  `externalType`, `isBinary`, `isText`; `<readFileStream>`'s `next:`, `upTo:`;
  `<FileStream factory>`'s `read:`, `read:type:`, `write:`, `write:mode:`,
  `write:mode:check:type:` — with `<sequencedStream>`, `<gettableStream>` and `<puttableStream>`
  as the collection streams have them. One API over `SystemFile` and TESSERA's `SystemData`,
  every path within what the host grants (`--assets-dir`, `--sources-dir`, the data
  directory).
- **L5 (M):** outgoing TCP and a small HTTP client on TESSERA's
  `NetSocket class >> connectToPort:timeoutMillis:`. No ANSI protocol.

### Deferred: L2's Unicode part (M10, D168) and the parcel

- **M10:** `Character >> isLetter`, `isUppercase`, `isLowercase`, `isAlphaNumeric`, `isSeparator`,
  `asUppercase`, `asLowercase` for every code point; `String >> asUppercase`, `asLowercase`,
  `sameAs:`, `capitalized`, `trimSeparators` with them; collation and normalisation. Until then
  these follow ANSI's ASCII tables, which the standard allows.
- **The compatibility parcel:** in-place `sort` and `sort:` (row 19), `Object >> value`,
  `veryDeepCopy`, `storeString`, `storeOn:`, VisualWorks' `bindWith:` (proposed row P8), the
  globals `FloatD`, `FloatE`, `FloatQ` (proposed row P7).
- **Tools, not round L:** `Object >> halt` and `inspect` (the debugger's work, M10's "debugger
  edit and restart").

## 8. Decisions before L1

Each with a recommendation (marked **Recommended**).

1. **`ScaledDecimal`'s place.** ANSI's `<scaledDecimal>` and `asScaledDecimal:`; the scanner
   already reads `1.50s2` and `3s` (`NumberParts` classifies them), and the lowering refuses them
   (`mt-boot`'s `lower.rs`: no corpus class).
   - (a) a value class in the kernel, with its literal: the lowering and the in-image compiler
     build it, an exact decimal (a `Fraction` or integer with its scale), printing `1.50s2`;
   - (b) the class without the literal (`asScaledDecimal:` only);
   - (c) the compatibility parcel.

   **Recommended: (a)**, in L1a: exact decimals are what money needs, both oracles have them
   (VisualWorks as `FixedPoint`), and the scanner is done. If the literal needs a new literal kind
   in the image, the image format's ADR is amended in L1a.
2. **`printString:` versus `printString: base`, and the radix.** Today `printString: base` and
   `printStringBase:` answer the digits (`'FF'`, `'-FF'`), as both oracles mean `printString:`;
   ANSI's `printStringRadix:` answers the digits alone, Pharo's and VisualWorks' `'16rFF'`.
   **Recommended:** `printString:` stays `printString: base` (no width meaning); `printStringRadix:`
   answers `'16rFF'` as both oracles (proposed row P9 records ANSI's digits-only reading);
   `printOn:base:showRadix:` as ANSI; `printPaddedWith:to:` as both oracles
   (`5 printPaddedWith: $0 to: 3` is `'005'`); floats keep printing in base 10 only (row 10).
3. **`deepCopy`'s semantics.** Pharo's `deepCopy` copies each field's `deepCopy` without a map (its
   comment warns that cycles are not preserved), its `veryDeepCopy` keeps sharing and cycles; values
   are their own copies here (row 2, §1.7). **Recommended:** `deepCopy` copies the receiver and,
   recursively, each identity object the caller owns that it reaches, each once (a map keeps sharing
   and cycles); values, read-only objects, classes and methods, region 0's and the shared regions'
   objects and the protocol objects (`SharedReference`, `Future`, actor references and, on TESSERA,
   `RemoteStandIn`) are answered as themselves. The copy is allocated where `copy` allocates.
   `veryDeepCopy` is the parcel's alias (P8). Since slice WS-K72 (D178) a region-0 or shared
   region's receiver's deep copy is made from its snapshot, taken in one transaction as `copy`
   takes it, outside the transaction: the snapshot deep-copied in place, or a class's own
   `deepCopyInto:` run over it (`IdentityObject >> deepCopy`, the one test); the protocol objects
   and the `Kernel-Shared` facilities opt out and answer themselves. Since slice WS-K75 (the
   administrator's decision D180, amending this decision) reading suffices: every object of a
   region the walk reaches is copied, region 0's and the shared regions' included, into the
   caller's allocation domain, and the whole graph is read in one transaction once the walk is
   about to read an object another execution may write; `Smalltalk`, `Transcript`, `Processor`,
   `DynamicBinding` and `ProcessLocal` opt out as facilities, and the snapshot path is gone.
4. **`Random`'s seeding.** §30.4: a process-local pseudorandom generator is ordinary transactional
   state, external entropy an external-effect interface, distinct protocols (row 12).
   **Recommended:**
   - `Random` is an owned identity object whose state rolls back with an aborted attempt (a
     retried attempt draws the same numbers);
   - `Random seed: anInteger` gives the same sequence on every platform and executor, from a
     documented generator whose arithmetic stays in `SmallInteger`s (xoshiro128**, for example) —
     not Pharo's or VisualWorks' sequences (proposed row P10);
   - `Random new` seeds itself from `SystemEntropy` at creation (refused inside a transaction, as
     every external input);
   - `atRandom` and `shuffled` use a process-local default generator (a `local` class-side binding,
     row 32), seeded from entropy, except under `manytalk test`, where the run's seed seeds it so
     that a test replays.
5. **`Dictionary >> collect:`.** It answers an `OrderedCollection`; ANSI and Pharo answer a
   dictionary with the same keys, VisualWorks a `Bag`. **Recommended:** ANSI's and Pharo's, in
   L1c; code that wants the values' collection writes `values collect:`.
6. **Text streams over strings.** A `String` is a value (row 1) and `WriteStream on:` a `String`
   fails (section 6, item 7); classic code writes `WriteStream on: String new`, ANSI
   `WriteStream with: ''`, Pharo `String new writeStream` and `String streamContents: [:s | …]`.
   **Recommended:** each of these answers a `StringBuilder` (seeded with the string's contents
   where the form appends to one), which has the puttable protocol and whose `contents` is the
   finished `String`; `ReadWriteStream on:` a `String` likewise; row 1's text names the
   `StringBuilder` itself rather than `WriteStream on: StringBuilder new`.
7. **`Point`.** `Number >> @` exists and refuses (`shouldNotImplement`). **Recommended:** a value
   class `Point` in L1a (`x`, `y`, arithmetic, `=`, `printOn:` as `3@4`): `@` is everyday in both
   oracles and costs little; `Rectangle` and the graphics stay out.
8. **L1 as one slice or two.** At this scope L1 is about L: 96 entries tagged L1a and 179 tagged
   L1c in sections 3 and 4. **Recommended:** two slices, **L1a** (objects, reflection, exceptions,
   numbers, printing, assertions, `Random`, `ScaledDecimal`, `Point`: mostly `Kernel-Objects`,
   `Kernel-Exceptions`, `Kernel-Numbers`, `Kernel-Values`) and then **L1c** (`Bag`,
   `SortedCollection`, `Stack` and the collection, string and stream selectors:
   `Kernel-Collections`, `Kernel-Text`), one after the other. They are not disjoint: L1a's
   `atRandom` and `shuffled` go into `SequenceableCollection` and `ValueSequence`, which L1c
   rewrites, and L1c's `String >> asNumber` uses L1a's `Number readFrom:`. L1b (a heap walk in
   the runtime and `Behavior`) may run beside L1c once L1a has landed.

## 9. Proposed compatibility rows

Classic behaviours ManyTalk does otherwise, met by this audit and not yet in the
[compatibility plan](../../use/compatibility-plan.md). Proposals only, numbered P1 to P10 here; each takes the
plan's next number when the slice that meets it lands (or when the administrator accepts it).

| # | Area | Classic behaviour | ManyTalk behaviour | Bridge idea (compatibility parcel) | Status |
|---|---|---|---|---|---|
| P1 | `ByteArray` as a value | `ByteArray new: n`, `at:put:`, `replaceFrom:to:with:startingAt:` on any byte array | a `ByteArray` is a value, as a `String` is (row 1); `ByteBuffer` holds mutable bytes (`ByteBuffer new: n`, `at:put:`, `asByteArray`) | `ByteArray new:` answering a `ByteBuffer` in compatibility mode | deferred |
| P2 | String order | Pharo and VisualWorks compare strings with `<` ignoring case (`'abc' < 'ABD'` is true); Pharo's `compare:` answers 1, 2 or 3 ignoring case | code-point order, case-sensitive, consistent with `=`; `compare:` answers -1, 0 or 1; ANSI leaves the collation to the implementation; Unicode collation is M10's | `caseInsensitiveLessOrEqual:`-style selectors; sorting with `asLowercase` keys | none |
| P3 | `asInteger` | ANSI: `asInteger` rounds (§5.6.2.16) | truncates, as Pharo and VisualWorks (`3.7 asInteger` is 3) | none — the oracles agree | none |
| P4 | Fraction printing | ANSI and VisualWorks print `1/2` | `(1/2)`, as Pharo | none | none |
| P5 | `messageText` | ANSI: nil when the signaler gave no text | `description` when no text was given, as Pharo | none | none |
| P6 | `ZeroDivide dividend:` | ANSI: signals the division by zero | answers the exception unsignaled, as Pharo's `(ZeroDivide dividend: x) signal` | none | none |
| P7 | Float kinds | ANSI's `FloatE`, `FloatD`, `FloatQ` globals, each a `<floatCharacterization>` | one binary64 `Float`; `asFloatD`, `asFloatE`, `asFloatQ` answer it (L1a) | the three globals bound to `Float` | deferred |
| P8 | Object conveniences | Pharo's `Object >> value`, `veryDeepCopy`, `storeString` and `storeOn:`; VisualWorks' `bindWith:` | absent: a non-block is not a valuable; `deepCopy` keeps sharing (decision 3); ANSI leaves `storeString` out and the sources are Tonel; `format:` (L1c) | the four in the parcel | deferred |
| P9 | `printStringRadix:` | ANSI: the digits alone | `'16rFF'`, as Pharo and VisualWorks (if decision 2 is taken as recommended) | none | none |
| P10 | `Random`'s sequences | Pharo's Park–Miller and VisualWorks' generators: `Random seed: 42` gives their numbers | a documented generator of its own: the same numbers on every platform, not the oracles' (decision 4) | none | none |

Slice WS-L1a adopted P3 to P10 as the plan's rows 42 to 49 and updated rows 10 and 12.

Row 19 changes as D168 says (`SortedCollection` into the kernel, beside `Bag` and `Stack`; in-place
`sort:` stays the parcel's). Rows 1 (decision 6), 11 (L3), 12 (L1a) and 14 (L1c) are met by the
slices above and updated by them.
