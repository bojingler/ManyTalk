# 7. When something goes wrong

*Learn, for whoever begins with ManyTalk. About twenty-five minutes. You need: [6. A group of tasks](06-a-group-of-tasks.md).
Next: [8. Transactions](08-transactions.md).*

In this step you handle errors, and go on where they were.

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

`[ … ] ensure: [ … ]` runs the second block after the first, error or not.

## Go on where it was

Here the work waits while the handler decides. The code around the error can offer ways to go on, each a
[*restart*](../use/glossary.md#restart) with a name:

```smalltalk
[ 10 + ([ Error signal: 'no price' ] withRestart: #useValue do: [ :price | price ]) ]
    on: Error
    do: [ :error | error invokeRestart: #useValue with: 5 ]
"=> 15"
```

- `withRestart:do:` offers a way, `#useValue`, and says what it does: here it takes the price it is given.
- The handler outside knows which way is right: this one, with 5.
- The addition goes on. With `return:` it would be lost.

A division by zero offers `#resume` by itself: go on with this value.

## Decide while it waits

In the workspace you can be the handler. Tick **Wait at errors**, and print `10 + (1 / 0)`. It stops and shows
[the ways to go on](../use/web-tools.md#when-an-evaluation-fails-wait-at-errors). Type `5` into the field and press Return: 15.

Now print `Account new isEmpty`. It waits too: write the missing method in the browser.

```smalltalk method Account
isEmpty
	^ balance = 0
```

Come back and press **Send again**. The program goes on: `true`. Then untick the box.

## The same in other processes

Your handler doesn't run in another process. So send your decision along, as an
[*answer plan*](../use/glossary.md#answer-plan):

```smalltalk
#(1 0 4)
    parallelCollect: [ :n | 12 / n ]
    answering: (AnswerPlan on: ZeroDivide choose: #resume with: { 0 })
"=> #(12 0 3)"
```

The braces make a list of values.

## Try it yourself

Compute `12 / 0 + 1`, and choose `#resume` with 5 in a handler.

<details><summary>One way</summary>

```smalltalk
[ 12 / 0 + 1 ] on: ZeroDivide do: [ :error | error invokeRestart: #resume with: 5 ]
"=> 6"
```

</details>

## What you know now

- `on:do:` handles an error, and a restart lets the work go on.
- For other processes you decide in advance.

*Look it up: [Exceptions](../use/library/exceptions.md). Why: [Errors and restarts](../understand/errors-and-restarts.md).*
