# 3. Several things at once

*Learn, for whoever begins with ManyTalk. About ten minutes. You need: [2. Your first class](02-your-first-class.md).
Next: [4. Lending an object](04-lending-an-object.md).*

In this step you start work beside your own, collect the results, and see what ManyTalk refuses, and why.

Type each example into the workspace, select it and press **Print it**.

## Start something and go on

```smalltalk
| product |
product := [ (1 to: 30) inject: 1 into: [ :a :b | a * b ] ] future.
{ 6 * 7. product value }
"=> #(42 265252859812191058636308480000000)"
```

The block multiplies the numbers from 1 to 30. [`future`](../use/glossary.md#future) starts it in a
[*process*](../use/glossary.md#process) of its own, work that goes on beside yours, and answers at once. You go on with
`6 * 7` meanwhile. `value` waits, if it has to, and answers the result.

## The same for a whole list

```smalltalk
#('one' 'three' 'fifteen') parallelCollect: [ :word | word size ]
"=> #(3 5 7)"
```

It reads like `collect:`. Each word gets a process of its own, and the results come in the order of the list, whoever
is ready first.

## When something goes wrong

```smalltalk
| broken |
broken := [ 1 / 0 ] future.
[ broken value ] on: ZeroDivide do: [ :error | error return: 'nothing' ]
"=> 'nothing'"
```

The error happened in the other process. You get it where you ask for the result, and `on:do:` handles it there, like
`try` and `catch`. The transcript beside the workspace reports it too.

## What you can't take along

```smalltalk
| words |
words := OrderedCollection new.
words add: 'one'.
[ words size ] future value
"=> BoundaryViolation: the block cannot be spawned: it captures words (an OrderedCollection) …"
```

An `OrderedCollection` is a list that can change, and it belongs to you. If two processes could change it at the same
time, the result would depend on luck. So ManyTalk refuses it before the block begins, and the message names the
variable. Take along what cannot change, here the number:

```smalltalk
| words count |
words := OrderedCollection new.
words add: 'one'.
count := words size.
[ count + 1 ] future value
"=> 2"
```

## On all processors

The processes run at the same time, on all processor cores but one. Their order may differ each time, the answers don't.
With `./manytalk serve --reference --open` they take turns, always alike.

## Try it yourself

Compute the squares of 1 to 5 side by side, and then their sum. *(One way: `((1 to: 5) parallelCollect: [ :n | n * n ])
inject: 0 into: [ :a :b | a + b ]`. It answers 55.)*

## What you know now

- `future` starts one block, `parallelCollect:` one for each element.
- `value` waits, and it is where errors arrive.
- What can change stays with its owner. The next step shows how to lend it.

*Look it up: [Futures](../use/library/futures.md), [Parallel collections](../use/library/parallel-collections.md).*
