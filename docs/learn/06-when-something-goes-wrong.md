# 6. When something goes wrong

*Learn, for whoever begins with ManyTalk. About ten minutes. You need: [5. A group of tasks](05-a-group-of-tasks.md).
Next: [7. Transactions](07-transactions.md).*

In this step you handle errors, signal your own, and let a program go on where the error was.

## Handle an error

```smalltalk
[ 12 / 0 ] on: ZeroDivide do: [ :error | error return: 0 ]
"=> 0"
```

After `on:` stands the class of the error, after `do:` the *handler*. `return:` gives the whole expression another
answer. `on: Error do:` takes every error.

## Signal your own

```smalltalk
| withdraw |
withdraw := [ :amount |
    amount > 100 ifTrue: [ Error signal: 'not enough money' ].
    100 - amount ].
[ withdraw value: 500 ] on: Error do: [ :error | error return: error messageText ]
"=> 'not enough money'"
```

`value:` runs a block with an argument. After the error the last line of `withdraw` isn't reached.

## Tidy up in any case

```smalltalk
| log |
log := OrderedCollection new.
[ [ 1 / 0 ] ensure: [ log add: 'tidied up' ] ]
    on: ZeroDivide
    do: [ :error | error return: nil ].
log first
"=> 'tidied up'"
```

The block after `ensure:` runs, whether there was an error or not. It also runs in a child that its group stops.

## Go on where it was

In many languages the work is lost once an error is handled. Here it waits while the handler decides, and the code
around the error can offer ways to go on, each a [*restart*](../use/glossary.md#restart) with a name:

```smalltalk
[ #(1 0 4) collect: [ :n |
    [ 12 / n ] withRestart: #useValue do: [ :value | value ] ] ]
        on: ZeroDivide
        do: [ :error | error invokeRestart: #useValue with: 0 ]
"=> #(12 0 3)"
```

The inner code knows which ways there are. The handler outside knows which one is right, and chooses. Then `collect:`
goes on with the next number. With `return:` the other results would be lost.

## The same in other processes

A handler of yours doesn't run in another process. So you send your decision along, as an
[*answer plan*](../use/glossary.md#answer-plan):

```smalltalk
#(1 0 4)
    parallelCollect: [ :n | 12 / n ]
    answering: (AnswerPlan on: ZeroDivide choose: #resume with: { 0 })
"=> #(12 0 3)"
```

A division by zero always offers the restart `#resume`: go on with this value as the result.

## Try it yourself

Compute `12 / 0 + 1`, and choose `#resume` with 5 in a handler.
*(One way: `[ 12 / 0 + 1 ] on: ZeroDivide do: [ :error | error invokeRestart: #resume with: 5 ]`. It answers 6.)*

## What you know now

- `on:do:` handles, `Error signal:` signals, `ensure:` tidies up.
- A restart lets the work go on after an error.
- For other processes you decide in advance.

*Look it up: [Errors and restarts](../use/language.md#errors-and-restarts). See it in full:
[a child that asks](../understand/programming-model/33-supervised-child.md).*
