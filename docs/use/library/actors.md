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
| `Actor spawn: [ … ] asSafeCallable` | the same with what the block answers. The actor evaluates it, in its first turn |
| `Actor spawn: … with: anActorSpec` | the same, with a name or a limit, and for a class with arguments |
| `control reference` | the address, which may go to every process |
| `control close` | ends the actor. The control stays with the process that has made the actor, and goes to no other |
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

## Hand over what you have built

What you send has to be a value, or it has to become the actor's. Build it in a [region](../../understand/ownership.md), and send the
whole region with a `TransferArgument`. Nothing is copied, however large it is:

```smalltalk
| region names shop |
region := OwnedRegion create.
names := region allocateDuring: [ OrderedCollection with: 'ink' with: 'pen' ].
shop := (Actor spawn: OrderedCollection) reference.
shop send: #add: with: (TransferArgument root: names unit: (TransferUnit define: region)).
[ names size ] on: OwnershipError do: [ :error | 'not mine any more' ]
"=> 'not mine any more'"
```

The actor's method gets the argument, and asks it for what it holds:

```text
adopt: argument
    names := argument root.
    argument region unit unseal
```

`root` is enough for using the object. Dissolve the unit, as the last line does, if the actor wants to allocate more in the region. To
hand it on, make a new argument: each goes once. A reference into the region that you have kept is no use to you any more. You may send it to
the same actor in a later message, `shop send: #reprice: with: anItem`, and the actor can use it. Until a message has been accepted, all of it is yours, and after a refusal you
can send the same argument again.

Regions that refer to each other go in one message, each with an argument of its own, in any order. By itself either is refused,
because it would lead the actor to what stays with you:

```smalltalk
| one two names prices first second shop alone |
one := OwnedRegion create.
two := OwnedRegion create.
names := one allocateDuring: [ OrderedCollection with: 'ink' ].
prices := two allocateDuring: [ OrderedCollection with: names with: 3 ].
names add: prices.
first := TransferArgument root: names unit: (TransferUnit define: one).
second := TransferArgument root: prices unit: (TransferUnit define: two).
shop := (Actor spawn: OrderedCollection) reference.
alone := [ shop send: #add: with: first. #gone ] on: BoundaryViolation do: [ :error | #refused ].
shop send: #addAll: with: { first. second } asReadOnlyCopy.
{ alone. first state. second state }
"=> #(#refused #accepted #accepted)"
```

## Start an actor with what you have built

`Actor createFrom:` takes the same argument. Its root is the actor then, as it is, and the actor can work at once:

```smalltalk
| region names creation |
region := OwnedRegion create.
names := region allocateDuring: [ OrderedCollection with: 'ink' with: 'pen' ].
creation := Actor createFrom: (TransferArgument root: names unit: (TransferUnit define: region)).
(creation reference request: #size) value
"=> 2"
```

`Actor createWith:arguments:` builds the actor in its own first turn, by a block that holds nothing of yours:

```smalltalk
| creation |
creation := Actor createWith: [ :size | Array new: size withAll: 0 ] asSafeCallable arguments: { 3 }.
creation initialization value.
(creation reference request: #size) value
"=> 3"
```

Both answer three things. `reference` is for everybody who sends to the actor, and `control` ends it (`creation control terminate`).
`initialization` is a future that completes once the actor can take messages. If the block fails, it fails with the
same error, and the actor ends. You are told of it even if you never ask: in the Transcript, or by the `reporter` of your `ActorSpec`.

`Actor spawn:` is the short form of `createWith:arguments:`, and answers the control alone. So two things are missing:

- **the initialization.** You can't wait until the actor is ready, nor ask why its start has failed. The report comes all the same;
- **arguments for the block,** and with them a region that the actor shall have from the start.

Take `createWith:arguments:` where one of them matters. For a class, this is the same as `Actor spawn: Counter`:

```text
(Actor createWith: [ Counter newActorBehaviour: nil ] asSafeCallable arguments: {}) control
```

`newActorBehaviour:` is the method that a class defines to set up its actor. Its argument is `nil` under `spawn:`, or the `arguments` of the
`ActorSpec`, and the default is `new`. So don't write `Counter new` there: if the class has such a method, the actor isn't set up.

Whoever else shall send to the actor gets its `reference`. The control goes to no other process.

## Errors

| Error | When |
|---|---|
| the actor's own error | at `value` of a `request:`. After a `send:` it is reported in the transcript, and the actor goes on |
| `MailboxFull` | the mailbox is full |
| `BoundaryViolation` | an argument or a reply that belongs to one process or actor, and a block that isn't a safe callable, for `spawn:`. A `TransferResult`, which is what a task answers: send a `TransferArgument`. For a region that you hand over, also an object in it that refers to what stays with you, as long as you hold that object: the text names its class. Let go of it first, or make it outside the region |
| `BorrowConflict` | a region that you hand over while a part of it is lent |
| `TransferStateError` | a `TransferArgument` that has gone already, or whose unit has been dissolved |
| `OwnershipError` | a unit that is no longer yours |
| `TransactionEffectError` | `spawn:`, `send:` or `request:` inside a transaction |

Two actors that wait for each other's reply wait for ever:
[how to avoid it](../../understand/programming-model/06-actor-wait-cycle.md).

**See also:** [Which one do I take?](which-one.md), [Transactions](transactions.md),
[Work over a receiver](../../understand/programming-model/work-over-a-receiver.md)
