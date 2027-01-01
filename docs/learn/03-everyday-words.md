# 3. Everyday words

*Learn, for whoever begins with ManyTalk. About twenty minutes. You need: [2. Your first class](02-your-first-class.md).
Next: [4. Several things at once](04-several-things-at-once.md).*

In this step you meet what nearly every program uses.

## Texts

```smalltalk
'There are ' , 3 printString , ' words'
"=> 'There are 3 words'"
```

`,` joins two texts. `printString` makes a text of a number.

`Transcript show: 'Hello'; cr` writes a line into the transcript, at the right of the workspace.

## Yes or no

```smalltalk
| age |
age := 20.
age >= 18 ifTrue: [ 'adult' ] ifFalse: [ 'child' ]
"=> 'adult'"
```

Square brackets hold a *block*: code that you hand over, and that runs if it is needed.

## Lists

```smalltalk
#(3 1 2) collect: [ :n | n * n ]
"=> #(9 1 4)"
```

`#(3 1 2)` is a list written out. `{ 1 + 2. 'hello' size }` is one made of answers, between full stops. `collect:`
runs the block for each element, here called `n`, and answers the results. `do:` only runs it. `select:` answers the elements for
which it is true.

One value out of many:

```smalltalk
#(3 1 2) inject: 0 into: [ :sum :n | sum + n ]
"=> 6"
```

`sum` begins with 0, then is what the turn before answered.

## A dictionary

```smalltalk
| ages |
ages := Dictionary new.
ages at: 'Ada' put: 36.
{ ages at: 'Ada'. ages at: 'Bob' ifAbsent: [ 0 ] }
"=> #(36 0)"
```

It keeps a value for each key. The block after `ifAbsent:` is for a key without one.

## What else can a text do?

In the browser press **Package ▾**, then **Find class…**, type `String`, and press Return. The protocols sort its methods
by what they are for. In **Method ▾**, **Senders** shows where a method is used, and **Implementors** which classes have it.

The lists show only `String`'s own methods. Others come from superclasses; ask from which:

```smalltalk
String whichClassIncludesSelector: #copyFrom:to:
"=> ValueSequence"
```

## A small program

```smalltalk
| counts |
counts := Dictionary new.
'to be or not to be' substrings do: [ :word |
    counts at: word put: (counts at: word ifAbsent: [ 0 ]) + 1 ].
counts keys sorted do: [ :word |
    Transcript show: word , ': ' , (counts at: word) printString; cr ].
counts size
"=> be: 2"
"=> not: 1"
"=> or: 1"
"=> to: 2"
"=> 4"
```

`substrings` cuts a text at its spaces. The answer is `4`. The other lines stand in the transcript.

## Try it yourself

Which of these words have more than two letters?

<details><summary>One way</summary>

```smalltalk
'to be or not to be' substrings select: [ :word | word size > 2 ]
"=> #('not')"
```

</details>

## What you know now

- A block is code that you hand over.
- **Find class…** leads to what you don't know.

*Look it up: [Collections](../use/library/collections.md), [Find class](../use/web-tools/browser.md#find-a-class).*
