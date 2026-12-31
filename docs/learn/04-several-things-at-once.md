# 4. Several things at once

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need: [3. Everyday words](03-everyday-words.md).
Next: [5. Lending an object](05-lending-an-object.md).*

In this step you start work beside your own, and collect the results.

## Start something and go on

```smalltalk
| product |
product := [ (1 to: 30) inject: 1 into: [ :a :b | a * b ] ] future.
{ 6 * 7. product value }
"=> #(42 265252859812191058636308480000000)"
```

The block multiplies the numbers `1 to: 30`. [`future`](../use/glossary.md#future) starts it in a
[*process*](../use/glossary.md#process) of its own, work that goes on beside yours, and answers at once. `value` waits, if
it has to, and answers the result.

## The same for a whole list

```smalltalk
#('one' 'three' 'fifteen') parallelCollect: [ :word | word size ]
"=> #(3 5 7)"
```

Each word gets a process of its own. The results come in the order of the list.

## Is it faster?

The same work twice, in milliseconds:

```smalltalk
| start one many |
start := SystemClock monotonicMillis.
(1 to: 16) collect: [ :i | (4000 + i) factorial ].
one := SystemClock monotonicMillis - start.
(1 to: 16) parallelCollect: [ :i | (4000 + i) factorial ].
many := SystemClock monotonicMillis - start - one.
{ one. many }
"=> #(330 45), for example"
```

This is from 16 processor cores. The more you have, the smaller the second number.

## When something goes wrong

```smalltalk
| broken |
broken := [ 1 / 0 ] future.
[ broken value ] on: ZeroDivide do: [ :error | error return: 'nothing' ]
"=> 'nothing'"
```

The error happened in the other process. You get it where you ask for the result, and `on:do:` handles it, like `try` and
`catch`.

## What may cross

```smalltalk
| words |
words := OrderedCollection new.
words add: 'one'.
[ words size ] future value
"=> BoundaryViolation: the block cannot be spawned: it captures words (an OrderedCollection) …"
```

An `OrderedCollection` is a list that can grow, and it is yours, or *actor-owned*, a word of step 9. If two
processes could change it at once, the result would depend on luck. What can't change may go along: say
`count := words size` before the block, and use `count` in it.

A `future` also answers only what can't change, for several processes may ask for its `value`. What
`parallelCollect:` collects goes to you alone, so it may change.

## Try it yourself

Compute the squares of 1 to 5 side by side, and then their sum.

<details><summary>One way</summary>

```smalltalk
((1 to: 5) parallelCollect: [ :n | n * n ]) inject: 0 into: [ :a :b | a + b ]
"=> 55"
```

</details>

## What you know now

- `future` starts one block, `parallelCollect:` one for each element.
- `value` waits, and errors arrive there.
- What can change stays with its owner.

*Look it up: [Futures](../use/library/futures.md), [Parallel collections](../use/library/parallel-collections.md).*
