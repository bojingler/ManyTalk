# Actors

*Library reference. Learn it first: [9. Actors](../../learn/09-actors.md).
Exact rules: [specification §13 to §15](../../../spec/foundation_specification.md).*

*This page is a beginning: what isn't here may exist all the same. Not covered yet: a reporter of your own for
failed messages, an actor that closes itself.*

An object that takes one message after the other, and that nobody else touches.

```smalltalk
| counts |
counts := (Actor spawn: Dictionary) reference.
counts send: #at:put: with: #hits with: 1.
(counts request: #at: with: #hits) value
"=> 1"
```

| Message | What it does |
|---|---|
| `Actor spawn: aClass` | makes the actor with an instance of the class, and answers its `ActorControl` |
| `Actor spawn: aClass with: anActorSpec` | the same, with a name, a limit or arguments |
| `control reference` | the address, which may go to every process |
| `control close` | ends the actor |
| `reference send: #selector with: anObject` | puts a message into the mailbox and goes on |
| `reference request: #selector with: anObject` | the same, and answers a `Task` whose `value` is the reply |
| `Actor current` | inside an actor, its own reference. Take it along into a future, never `self` |

## The mailbox

It holds 1024 waiting messages (`Actor defaultMailboxCapacity`), and refuses the next one with `MailboxFull`. A specification sets
another limit, or lets the sender wait:

```smalltalk
| log |
log := (Actor
    spawn: OrderedCollection
    with: (ActorSpec build: [ :spec | spec capacity: 16; admission: #wait ])) reference.
1 to: 100 do: [ :i | log send: #add: with: i ].
(log request: #size) value
"=> 100"
```

`spec unbounded` takes away the limit of its own; what the whole image can hold remains one. `spec priority: 2` and `spec pool: #secondary` say
[how soon and where](futures.md#priority-and-pool) it works. `spec name: 'log'` names it, for [whoever looks](runtime-diagnostics.md).

## Errors

| Error | When |
|---|---|
| the actor's own error | at `value` of a `request:`. After a `send:` it is reported in the transcript, and the actor goes on |
| `MailboxFull` | the mailbox is full |
| `BoundaryViolation` | an argument or a reply that belongs to one process or actor. For a region that you hand over, a `TransferResult` as the argument, also an object in it that refers to what stays with you, as long as you hold that object: the text names its class. Let go of it first, or make it outside the region |
| `BorrowConflict` | a region that you hand over while a part of it is lent |
| `TransactionEffectError` | `spawn:`, `send:` or `request:` inside a transaction |

Two actors that wait for each other's reply wait for ever:
[how to avoid it](../../understand/programming-model/06-actor-wait-cycle.md).

**See also:** [Which one do I take?](which-one.md), [Transactions](transactions.md),
[Work over a receiver](../../understand/programming-model/work-over-a-receiver.md)
