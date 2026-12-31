# 7. When something goes wrong

*Learn, for whoever begins with ManyTalk. About twenty minutes. You need: [6. A group of tasks](06-a-group-of-tasks.md).
Next: [8. Transactions](08-transactions.md).*

In this step you handle errors, signal your own, and go on where the error was.

## Handle an error

```smalltalk
[ 12 / 0 ] on: ZeroDivide do: [ :error | error return: 0 ]
"=> 0"
```

After `on:` stands the class of the error, after `do:` the *handler*. `return:` gives the whole expression another
answer. `Error` means every error.

## Signal your own

```smalltalk
| withdraw |
withdraw := [ :amount |
    amount > 100 ifTrue: [ Error signal: 'not enough money' ].
    100 - amount ].
[ withdraw value: 500 ] on: Error do: [ :error | error return: error messageText ]
"=> 'not enough money'"
```

`value:` runs a block with an argument.

## Tidy up in any case

`[ … ] ensure: [ … ]` runs the second block after the first, error or not, and also in a child that its group stops.

## Go on where it was

Here the work waits while the handler decides, and the code around the error can offer ways to go on, each a
[*restart*](../use/glossary.md#restart) with a name:

```smalltalk
[ #('12' 'x' '30') collect: [ :text |
    [ text asInteger ifNil: [ Error signal: 'no number: ' , text ] ]
        withRestart: #useValue do: [ :value | value ] ] ]
            on: Error
            do: [ :error | error invokeRestart: #useValue with: 0 ]
"=> #(12 0 30)"
```

`asInteger` answers `nil`, nothing, if the text is no number. The inner code knows which ways there are. The handler outside
knows which one is right. Then `collect:` goes on with the next text. With `return:` the other results would be lost.

A division by zero offers a restart by itself, `#resume`: go on with this value as the result.

## Decide while it waits

In the workspace you can be the handler. Tick **Wait at errors**, and print `10 + (1 / 0)`. It stops and shows
[the ways to go on](../use/web-tools.md#when-an-evaluation-fails-wait-at-errors). Type `5` into the field and press Return: 15.

## The same in other processes

Your handler doesn't run in another process. So send your decision along, as an
[*answer plan*](../use/glossary.md#answer-plan):

```smalltalk
#(1 0 4)
    parallelCollect: [ :n | 12 / n ]
    answering: (AnswerPlan on: ZeroDivide choose: #resume with: { 0 })
"=> #(12 0 3)"
```

The braces make a list, for restarts with several values.

## Try it yourself

Compute `12 / 0 + 1`, and choose `#resume` with 5 in a handler.

<details><summary>One way</summary>

```smalltalk
[ 12 / 0 + 1 ] on: ZeroDivide do: [ :error | error invokeRestart: #resume with: 5 ]
"=> 6"
```

</details>

## What you know now

- `on:do:` handles, `Error signal:` signals, `ensure:` tidies up.
- A restart lets the work go on after an error. For other processes you decide in advance.

*Look it up: [Errors and restarts](../use/language.md#errors-and-restarts).*
