# Transactions

*Understand: why it works like that. How to write it: [8. Transactions](../learn/08-transactions.md) and
[the library's page](../use/library/transactions.md). Exact rules:
[specification §16 to §20](../../spec/foundation_specification.md).*

Eight processes count visits. Each counts a thousand:

```smalltalk
| visits |
visits := SharedStorage size: 1 initial: 0.
(1 to: 8) parallelDo: [ :p |
    1 to: 1000 do: [ :i | visits at: 1 put: (visits at: 1) + 1 ] ].
visits at: 1
"=> 3020, for example"
```

Nothing has failed, and more than half of the visits are gone. Two processes read the same number, both add one, and both write
the same result. Each access is right by itself, and the three together are wrong. So somebody has to say that they belong
together:

```smalltalk
| visits |
visits := SharedStorage size: 1 initial: 0.
(1 to: 8) parallelDo: [ :p |
    1 to: 1000 do: [ :i | Transaction atomic: [ visits at: 1 put: (visits at: 1) + 1 ] ] ].
visits at: 1
"=> 8000"
```

## Why not locks?

With a lock one says *who has to wait*. That works, and most programs in the world do it. It has three troubles:

- **One forgets it.** The lock and the thing that it guards are connected only in the head of whoever wrote it.
- **Two locks wait for each other.** I have the first and want the second, you the other way round. Against that there is only an
  order that everybody has to know.
- **They don't add up.** `withdraw:` is right and so is `deposit:`. A transfer made of both isn't: between them the money is
  nowhere. To repair that, the locks have to come out of the two methods. Tim Harris, Simon Marlow, Simon Peyton Jones and Maurice
  Herlihy have made this argument, and built transactions that can be put together.

A transaction says *what belongs together*, and leaves the rest to the machine. If `withdraw:` and `deposit:` each have an
`atomic:` of their own, a third one around both makes one of them.

## How it is done, and what it costs

It hopes for the best. Your block runs at once and asks nobody. It notes what it has read of the shared objects, and keeps what it
writes to itself. At the end it looks: is everything that I have read still so? Then all that it has written becomes visible at
once. Otherwise somebody was quicker, and it starts again.

![Your first attempt reads 3. Meanwhile another process publishes 2. What the attempt has read is no longer true, so it runs once more, reads 2, and publishes 1.](images/transaction.svg)

So the costs are others than those of a lock:

- **The notes.** Each access to a shared object costs more inside, whether anybody disturbs or not. Your own objects are only
  remembered for the case that all is taken back.
- **The work for nothing.** An attempt that is lost has still been computed. If many processes change the same thing all the time,
  much is lost, and a lock or an actor would be faster.
- **No promise for the long ones.** A short transaction rarely meets another. One that reads ten thousand objects, while others
  change them, may begin again many times.

## Why you can't count the attempts

If a block may run twice, it must not be seen that it has. So ManyTalk takes back everything, and not only the shared objects:
your own objects too, and your variables.

```smalltalk
| var tries |
tries := 0.
[ Transaction atomic: [
    tries := tries + 1.
    Error signal: 'no ink' ] ]
        on: Error
        do: [ :error | error messageText ].
tries
"=> 0"
```

The same happens when an error leaves the block, as here: it is as if it had never begun. That goes further than elsewhere.
Clojure takes back what was written to its refs, and GemStone what belongs to the shared store; what the program keeps elsewhere
stays as it is. Here it is more work for the machine, and one thing less to think of.

## What must not stand in it

A letter that has been posted can't be taken back. A file, a connection, a new process, a message to an actor: none of them may
happen in an attempt that will perhaps be lost. ManyTalk refuses them, before anything has happened:

```smalltalk
Transaction atomic: [ [ 3 + 4 ] future ]
"=> TransactionEffectError: #future inside a transaction: it could not be undone, so nothing was done…"
```

Haskell does this more elegantly: there the types say what a transaction may do, and the compiler refuses the rest. In ManyTalk it
shows when the line runs. The way out is the same in both: decide in the transaction, and act after it.
`Transaction afterCommit: [ … ]` keeps the two together in the source.

## When an actor is the better choice

An actor owns its things, and takes one message after the other. Nothing is ever done twice.

| | Transaction | Actor |
|---|---|---|
| The change concerns | several shared things at once | one thing, always the same |
| The answer | is there when the block ends | comes later, or nobody needs it |
| Many at the same time | each loses attempts to the others | they stand in line, and nothing is lost |
| Files, connections, other processes | no | yes |
| Two together | `atomic:` around both | a third actor, or a protocol of your own |

A log, a printer, a connection to another computer: an actor. A transfer between two accounts, moving an order from one list to
another: a transaction. A counter that everybody changes all the time: best neither of them. Let each count for itself, and add up
at the end.

## Where it still hurts

- **A transaction can't wait** for something to change, for the queue to be no longer empty, say. Haskell has that, and the
  specification describes it. ManyTalk doesn't have it yet. A `SharedQueue` waits, outside a transaction.
- **You don't see that it runs again and again.** The program is right and slow. The browser's view of processes shows the
  [attempts](../use/web-tools/looking-inside.md#transactions-in-progress), if you think of looking there.
- **Short is an art.** What can be computed before, belongs before.

Transactions in memory go back to Maurice Herlihy and Eliot Moss. Clojure and Haskell have them in daily use. ManyTalk's follow an
algorithm of Dave Dice, Ori Shalev and Nir Shavit. [Credits](../../CREDITS.md) names the works.

**Next:** [Errors and restarts](errors-and-restarts.md) · **Before:** [Processes and tasks](processes.md)
