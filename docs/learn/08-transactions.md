# 8. Transactions

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need:
[7. When something goes wrong](07-when-something-goes-wrong.md). Next: [9. Actors](09-actors.md).*

In this step several values change together, or not at all.

## Storage for all

```smalltalk
| accounts |
accounts := SharedStorage size: 2 initial: 100.
Transaction atomic: [
    accounts at: 1 put: (accounts at: 1) - 30.
    accounts at: 2 put: (accounts at: 2) + 30 ].
{ accounts at: 1. accounts at: 2 }
"=> #(70 130)"
```

A [`SharedStorage`](../use/glossary.md#shared-storage) has a fixed number of places, here two with 100 in each. Every process
may read and write them. Only what can't change may stand there: numbers, texts, not your `Account`. The block after `atomic:`
is a [*transaction*](../use/glossary.md#transaction): others see the money in the one account or in the other, never in neither.

## An error undoes everything

```smalltalk
| accounts |
accounts := SharedStorage size: 2 initial: 100.
[ Transaction atomic: [
    accounts at: 1 put: (accounts at: 1) - 130.
    (accounts at: 1) < 0 ifTrue: [ Error signal: 'not enough money' ].
    accounts at: 2 put: (accounts at: 2) + 130 ] ]
        on: Error
        do: [ :error | error return: nil ].
{ accounts at: 1. accounts at: 2 }
"=> #(100 100)"
```

The first account was already below zero. When the error leaves the transaction, that is undone. So with your own objects:

```smalltalk
| list |
list := OrderedCollection new.
[ Transaction atomic: [ list add: 'bread'. Error signal: 'no' ] ]
    on: Error
    do: [ :error | error return: nil ].
list size
"=> 0"
```

## Many at once

```smalltalk
| count |
count := SharedStorage size: 1 initial: 0.
#(1 2 3 4) parallelDo: [ :i |
    1000 timesRepeat: [
        Transaction atomic: [ count at: 1 put: (count at: 1) + 1 ] ] ].
count at: 1
"=> 4000"
```

Take `Transaction atomic:` away, and leave only what is in its block. Some additions are probably missing then: two
processes read the same number, and each wrote one more.

With it, ManyTalk notices when another process has changed what a transaction read, and runs the block again. So a block
may run more than once.

## What can't be undone

Therefore ManyTalk refuses inside a transaction what it couldn't take back: starting a process, writing a file.

```smalltalk
Transaction atomic: [ [ 3 + 4 ] future ]
"=> TransactionEffectError: …"
```

Do it afterwards, with the answer of the transaction.

## Try it yourself

Let a transaction answer the sum of two places that hold 100 each.

<details><summary>One way</summary>

```smalltalk
| accounts |
accounts := SharedStorage size: 2 initial: 100.
Transaction atomic: [ (accounts at: 1) + (accounts at: 2) ]
"=> 200"
```

</details>

## What you know now

- In a transaction all changes happen, or none.
- It may run again, so it holds nothing that can't be undone.

*Look it up: [Transactions](../use/library/transactions.md). Why: [Transactions](../understand/transactions.md).*
