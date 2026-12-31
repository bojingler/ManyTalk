# 9. Actors

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need: [8. Transactions](08-transactions.md).
Next: [10. Your own application, with tests](10-your-own-application.md).*

In this step an object works by itself, and everybody may send it messages.

## An object with a letterbox

```smalltalk
| list |
list := (Actor spawn: OrderedCollection) reference.
list send: #add: with: 'bread'.
list send: #add: with: 'milk'.
(list request: #size) value
"=> 2"
```

An [*actor*](../use/glossary.md#actor) is an object that nobody else touches. `Actor spawn:` makes one from a class, here
a shopping list. What you hold is its `reference`, an address. You write to it in two ways:

- `send:` puts a message into the letterbox, and you go on. Nothing comes back.
- `request:` does the same, and answers something like a future. Its `value` waits for the reply.

The message is named by a symbol, `#add:`. Its argument follows after `with:`.

## Many may write

The reference may go to every process:

```smalltalk
| list |
list := (Actor spawn: OrderedCollection) reference.
#('bread' 'milk' 'salt') parallelDo: [ :each | list send: #add: with: each ].
(list request: #size) value
"=> 3"
```

The actor takes one message after the other. So nothing changes the list at the same time as something else, and you need
no transaction.

## What a reply can carry

The list belongs to the actor and stays there. Ask for a copy that can't change:

```smalltalk
| list |
list := (Actor spawn: OrderedCollection) reference.
list send: #add: with: 'bread'.
list send: #add: with: 'milk'.
(list request: #asLiteralArray) value
"=> #('bread' 'milk')"
```

With `#asArray` you would ask for a list that can change, and get a `BoundaryViolation`.

## When something goes wrong

After a `request:` the error arrives at `value`:

```smalltalk
| list |
list := (Actor spawn: OrderedCollection) reference.
[ (list request: #removeFirst) value ]
    on: Error
    do: [ :error | error return: error messageText ]
"=> 'Collection is empty'"
```

After a `send:` nobody waits for it, and the transcript reports it. In both cases the actor goes on.

## Which one when

| The object is needed | Take |
|---|---|
| by a few processes, for one piece of work | a loan (step 5) |
| by many, and several values change together | a transaction (step 8) |
| by many, for a long time, with a behaviour of its own | an actor |

## Try it yourself

Make your `Account` from [step 2](02-your-first-class.md) an actor, and let ten processes pay in 10 each.

<details><summary>One way</summary>

```smalltalk
| account |
account := (Actor spawn: Account) reference.
(1 to: 10) parallelDo: [ :i | account send: #deposit: with: 10 ].
(account request: #balance) value
"=> 100"
```

</details>

## What you know now

- An actor owns its object and takes one message after the other.
- `send:` doesn't wait, `request:` has a reply.

*Look it up: [Actors](../use/library/actors.md). See it in full:
[two that wait for each other](../understand/programming-model/06-actor-wait-cycle.md).*
