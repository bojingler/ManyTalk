# Ownership

*Understand: why it works like that. How to write it: [5. Lending an object](../learn/05-lending-an-object.md) and
[Plans](../use/library/plans.md). Exact rules: [specification §4](../../spec/foundation_specification.md).*

In ManyTalk you can hold an object and still not be allowed to look into it. That sounds like a nuisance. It is there because of
one kind of mistake.

## The trouble

Two processes add to the same list. A list is a few variables that belong together: the places, and where it begins and ends. One
process has taken the next free place and not yet said so when the other takes the same one. Now an element is missing, or the
list is broken, and nobody notices before something else goes wrong much later. It happens once in ten thousand runs, and never
while you are looking.

The mistake isn't rare. What is rare is that it shows. So the question is less how to forbid it than how to make it show. Here it
does:

```smalltalk
| list |
list := OrderedCollection new.
[ list add: 'ink' ] future value
"=> BoundaryViolation: …"
```

This fails on every run, before the other process exists. Nothing depends on who is quicker. ManyTalk doesn't ask whether somebody
else is at the list at this moment. It asks whose list it is.

## What others do

| | The thought | What you get | What it costs |
|---|---|---|---|
| **Java** | whoever has an object may use it, and the program agrees on locks | nothing is copied, nothing has to be declared | nobody tells you when a lock was forgotten |
| **Rust** | the types say who may write, and the compiler refuses the rest | the mistake is found before the program runs, and the check costs the running program nothing | the program has to be written so that the compiler can follow it |
| **Erlang** | processes share no objects, and a message is a copy | there is nothing to quarrel about | the copying, except for large binaries |
| **ManyTalk** | an object that can change has an owner, and each access is checked while the program runs | the mistake shows the first time that the line runs | a test at each access, and nothing is known before the line runs |

None of them is simply the best. Rust's rule, *many may read or one may write*, is also ManyTalk's. The difference is who checks
it, and when.

## Why not in the types?

Smalltalk has none. A variable holds any object, and a method is saved into a running image, alone, while its callers are at work.
A proof about the whole program would have to be made again at each save, and it would refuse programs that are right but hard to
follow.

A test at run time has an advantage of its own: it looks at the object in question, and not at every object that could be. It can
lend elements 1 to 3 of an array to one child and 4 to 6 to another, by numbers that were computed a moment ago. The price stands
in the table: a line that no test reaches keeps its mistake.

## Three ways out

![Lent for reading, everybody may read and nobody may write. Lent for writing, one child may read and write, and everybody else is refused, you too. Given away, only the new owner may.](images/ownership.svg)

**Lending.** You stay the owner, and a child gets access for as long as it works. Then it ends by itself, also after an error.
Nothing is copied. While the child writes, you are refused as well, for you are no less dangerous to it than anybody else. This
works because [a scope ends its children](processes.md#why-children-belong-to-a-scope) before it ends itself: a loan can't be
forgotten.

**Giving away.** Sometimes the other one shall keep it: a picture that an actor works on, a long list that a child has built. Then
the owner changes, and the object stays where it is. You still have the reference. It is of no use:

```smalltalk
| region list unit keeper |
region := OwnedRegion create.
list := region allocateDuring: [ OrderedCollection with: 'ink' with: 'pen' ].
unit := TransferUnit define: region.
keeper := (Actor spawn: OrderedCollection) reference.
keeper send: #add: with: (TransferArgument root: list unit: unit).
{ list == list. [ list size ] on: OwnershipError do: [ :error | error class ] }
"=> #(true OwnershipError)"
```

To be the same object is a question about the reference, and everybody may ask it. What is inside is a question to the owner.

The new owner gets the region too, with everything that goes with it. Whoever claims what a helper process has built can add to it, and
hand it on again:

```smalltalk
| receiver list region |
receiver := TransferReceiver new.
[ TransferResult build: [ OrderedCollection with: 'ink' ] ] futureTransferTo: receiver.
list := receiver claim.
region := receiver region.
region unit unseal.
region allocateDuring: [ list add: 'pen' copy ].
{ list size. region unit }
"=> #(2 nil)"
```

The unit arrives sealed, as it was sent, and `region unit unseal` opens it. `OwnedRegion containing: list` answers the same region, for
the owner alone.

**Having no owner.** The number 3 can't be changed, so nobody has to protect it. The same is true of every
[value](../use/language/values.md): strings, symbols, array literals, your own value classes. A value that holds only values goes
to every process without a word. That is the reason why a string can't be changed in ManyTalk, and why it is worth making a small
class a value class.

## And if several have to change the same thing?

Then say so. A `SharedStorage` or a `SharedRegion` belongs to nobody in particular, and everything in it may be changed by many.
There the old trouble is back, and a [transaction](transactions.md) deals with it, or an [actor](../use/library/actors.md) that
alone owns the thing and takes one message after the other. What ownership gives you is that this is the exception, that it is
made on purpose, and that it can be found in the source.

It also saves work elsewhere. What only one process can reach needs no lock and no care about who sees a change when. A
transaction has to watch shared objects alone.

## Where it still hurts

- **Each access costs a test.** It is short, and it is never free.
- **Handing over can take time.** As a rule the runtime looks at the unit alone, and that is quick. But if a helper was made in the
  region that refers to something of yours, a stream on your own list for instance, the runtime has to find out whether
  somebody still holds the helper. Then it goes through everything that the sender owns. For an actor that holds a million objects each
  such message took about 50 ms. Make helpers outside `allocateDuring:`, and it stays quick.
- **You have to think of copies.** An independent child gets values only, so a list becomes `asArray asReadOnlyCopy` first. If you
  copy much, lend it in a scope instead.
- **`[ self total ] future` is refused,** in nearly every method, for `self` is yours. It is often the first thing that one
  writes. [Work over a receiver](programming-model/work-over-a-receiver.md) has the ways around it.
- **The place is chosen at birth.** What is to be lent or given away has to be made in a region, and an object doesn't move into
  one later. So you have to know early that you will lend it, or copy it once.
- **The words are many:** region, footprint, plan. `parallelCollect:` over values needs none of them, so begin there.

## Where the ideas come from

That objects have owners, and that a compiler can use it, was worked out for object-oriented languages by David Clarke, John
Potter and James Noble. Rust brought lending and giving away into everyday use. That processes share nothing is Erlang's way. To
check ownership while a program runs is still a subject of research: [Dala](https://arxiv.org/abs/2109.07541), and
[regions for Python](https://pldi25.sigplan.org/details/pldi-2025-papers/64/Dynamic-Region-Ownership-for-Concurrency-Safety). So
ManyTalk can't point to decades of experience with it. [Credits](../../CREDITS.md) names the works.

**Next:** [Processes and tasks](processes.md)
