# Which one do I take?

*Library reference. For whoever wants to do something with several processes, and doesn't know yet with which class or message. Learn it first:
[steps 4 to 6, 8 and 9](../../README.md#learn).*

Three questions lead to the answer: How do you start the work? What does it need of yours? And who keeps what changes?

```smalltalk
| prices |
prices := #(3 5 8).
{ [ prices sum ] future value.
  prices parallelCollect: [ :each | each * 2 ].
  TaskScope run: [ :scope |
    | sum most |
    sum := scope fork: [ prices sum ].
    most := scope fork: [ prices max ].
    scope join.
    sum value - most value ] }
"=> #(16 #(6 10 16) 8)"
```

## Start the work

| You want | Take | It costs | It can't |
|---|---|---|---|
| one result, some time later | [`aBlock future`](futures.md) | a process | borrow anything of yours, or be stopped |
| the same, but you may stop it, or say how urgent it is | [`Task execute:`](futures.md#priority-and-pool) | a process | borrow anything of yours, or go to another process itself |
| the same work for each element of a list | [`parallelCollect:`, `parallelDo:`, `parallelReduce:initial:`](parallel-collections.md) | a process for each element. You wait for all | go on without the one that fails: its error stops the others |
| different pieces of work that belong together | [`TaskScope`](task-scope.md) | a process for each `fork:`. You wait at the end of the block | leave a child behind, or stand in a transaction |
| the first answer of several, or each as it comes | [`TaskScope` with `nextSettled`](task-scope.md#whichever-comes-first) | the same | |
| values from a long computation, as you ask for them | [`Generator`](collections.md#elements-on-demand) | one process | hand over what belongs to it |

**A process isn't free.** For a few additions a plain `collect:` is faster than `parallelCollect:`. Give each child a piece of work worth the start, and
[measure both](../../learn/04-several-things-at-once.md#is-it-faster).

## Give the work what it needs

| The child needs | Take | It costs | It can't |
|---|---|---|---|
| a number, a text, a symbol, `#( … )`, an object of a [value class](../language/values.md) | nothing: it goes along | nothing | be changed |
| a `var` temporary | `#(total)` in its [plan](plans.md#copies-of-temporaries) | a copy | change your variable |
| the contents of a list, only to read | `aList asArray asReadOnlyCopy` | a copy | hold an object that may not cross itself |
| a list or an object of yours, while you wait | [a loan](plans.md#lending) | no copy. The object must lie in a region, and you don't change it meanwhile | go to a future, a task or an actor |
| a part of a list each, to fill | [a loan of a range each](plans.md#lending) | the same | overlap |
| to give you an object that it has made, for good | [`parallelCollectTransfer:`](parallel-collections.md#objects-that-change-hands) | a region for each | keep it |

## Keep what several processes change

| You keep | Take | It costs | It can't |
|---|---|---|---|
| a few numbers or values | [`SharedStorage`](shared-collections.md#sharedstorage-a-few-places) | a check at each access | grow |
| values by their keys | [`SharedDictionary`](shared-collections.md#shareddictionary-values-by-key) | a transaction for each change | hold an object that belongs to one process |
| results that can be computed again | [`SharedCache`](shared-collections.md#sharedcache-what-can-be-computed-again) | less than the dictionary | promise that a result is still there |
| work or results on their way from one process to another | [`SharedQueue`](shared-collections.md#sharedqueue-one-after-the-other) | a transaction for each element, unless there is one process on each side | hold more than you said at the beginning |
| objects with methods of their own, a few of which change together | [a `SharedRegion` and a transaction](transactions.md#what-can-be-shared) | the work again, if somebody else was faster | send a message to an actor, write a file or start a process inside |
| a state that lives long, with a behaviour of its own | [an actor](actors.md) | each message waits for those before it | do two things at once, or answer with an object of its own |

**A transaction or an actor?** With a [transaction](transactions.md) everybody reads and changes the same things at the same time, and only those who get in
each other's way begin again. That is good for many things that are seldom changed together. An actor does one thing after the other. That is good if all want
the same thing, and if it also writes a file or talks to others.

## If you still aren't sure

- Does it change at all? If not, there is nothing to choose: a value goes wherever you want.
- Do you wait for the work anyway? Then lend, and copy nothing.
- Must two changes be seen together, or none? A transaction promises that, and so does an actor for what one message changes in it.
- Does it outlive the work that uses it? Then an actor, or a shared collection [in a constant of a class](shared-collections.md#one-for-the-whole-program).

**See also:** [The library](../library.md), [Processes and tasks](../../understand/processes.md) and [Ownership](../../understand/ownership.md), which say why
it works like that
