# Processes and tasks

*Understand: why it works like that. How to write it: [4. Several things at once](../learn/04-several-things-at-once.md),
[Futures](../use/library/futures.md), [TaskScope](../use/library/task-scope.md). Exact rules:
[specification §5 to §10](../../spec/foundation_specification.md).*

```smalltalk
((1 to: 10000) parallelCollect: [ :i | SystemClock sleepMillis: 200. i ]) size
"=> 10000"
```

Ten thousand processes, and each sleeps for a fifth of a second. One after the other they would take more than half an hour.
Together they take less than a second, and that on a computer with a handful of processors. How can that be, and what does it
change?

## Why a process is cheap

What the operating system calls a thread is precious. Each has a stack of its own, for which addresses are set aside, often
megabytes of them, and it is the system that changes from one to the next. So a program with threads is economical: it keeps a
few, hands them round, and breaks its work into small pieces that call each other back. After a while the program is about
threads, and no longer about its work.

A process in ManyTalk is an object in the image's memory. It has a stack too, but one that begins small and grows. A few threads,
one for each processor but one, pick up whichever process can go on. One that waits is on no thread at all. It costs a little
memory, and nothing else.

That is no invention of ManyTalk's. Erlang has worked like this for decades, Go is built on it, and Java has added it as virtual
threads. What it changes is the way in which one writes: **one process for each thing that happens,** written from top to bottom,
waiting where it has to wait.

Cheap doesn't mean free. A process pays off when it has something to do, or to wait for. To add two numbers, don't start
one.

## Why children belong to a scope

You call a method, and it answers. Is it finished? If it may have started something that still runs, you can't know. Nathaniel J.
Smith has compared that with the old `goto`: each reader has to follow where it may have gone. His answer is that whoever starts
children also waits for them, and it has become known as *structured concurrency*. A `TaskScope` is that.

![You start three children in a scope. One fails, the others are asked to stop, tidy up and end. Only then the error arrives at you.](images/scope.svg)

```smalltalk
| said |
said := SharedStorage size: 2 initial: false.
[ TaskScope run: [ :scope |
    scope fork: [
        [ said at: 1 put: true. [ true ] whileTrue: [ Processor yield ] ]
            ensure: [ said at: 2 put: true ] ].
    [ said at: 1 ] whileFalse: [ Processor yield ].
    Error signal: 'never mind' ] ]
        on: ScopeFailure
        do: [ :failure | { failure cause messageText. said at: 2 } ]
"=> #('never mind' true)"
```

The child would run for ever. Its owner gives up, and when the handler runs, the child has not only been asked to stop: it has
tidied up and is gone. So whatever you lent it is yours again, and no line that you write after a scope has to ask whether
something is still going on.

The price is that you wait: for the slowest child, and after an error for the slowest to tidy up. If something really shall go on
by itself, start it with `future`. Then it is visible that you have let it go.

## Why errors and cancellations travel

They go in opposite directions. **An error goes up.** A child's handlers are its own, for it is another process, perhaps on
another processor. An error that it doesn't handle can't break into what you are doing at this moment. It waits where you ask for
the result, or for the end of the scope. **A cancellation goes down,** from the scope to its children and theirs, for nobody is
left who would want their results.

A cancellation is a request. It is delivered where the child waits or passes a safe point, and then every `ensure:` runs. To break
the child off in the middle of a line would be quicker, and it would leave behind whatever was half done. So a child that waits
for the system, or that tidies up at length, lets you wait as well.

## What the order of things means

Within a process everything happens in the order in which it is written. Between two processes there is no order, unless one waits
for the other. You can neither rely on the first future being ready first, nor on the lines of the transcript. That is hard to get
used to, and two things make it easier.

**Results have the order of the question,** not that of the work. Here the last child is made to finish first:

```smalltalk
| turn |
turn := SharedStorage size: 1 initial: 1.
#(3 2 1) parallelCollect: [ :n |
    [ (turn at: 1) = n ] whileFalse: [ Processor yield ].
    turn at: 1 put: n + 1.
    n * 10 ]
"=> #(30 20 10)"
```

**Shared memory has one story.** All processes see the changes of shared objects in one and the same order. In some languages a
thread may see the second change and not yet the first, unless the program takes care. Here it can't.

To look for a mistake that depends on the order, take away the chance: `manytalk test` runs on one processor, chooses the order by
a seed, and repeats it with the same seed.

## When more processors don't help

| The reason | What to do |
|---|---|
| The pieces are too small. Starting and collecting costs more than the work | `parallelCollect:` over larger pieces. [Measured](../../README.md#how-it-compares): a hundred thousand tiny futures, started one by one, gain nothing |
| One part can't be divided. If a tenth of the work has to be done by one, sixteen processors make it six times as fast, and no number of them ten times (Gene Amdahl) | make that part smaller |
| All want the same thing at the same time | let each count for itself, and add up at the end |
| It waits for a disk or another computer | many processes help, many processors don't |

## Where it still hurts

- A run is no longer like the other. What went well a hundred times may still be wrong.
- Two processes that wait for each other wait for ever. If nobody else can go on either, `manytalk run` ends and says who waits for
  what. In a server others go on. There the browser [shows the circle](../use/web-tools/looking-inside.md), and breaking it is up
  to you.
- All processes stand still for the moment in which the memory is tidied up.

Structured concurrency is young, also elsewhere: Python's Trio library has it, Kotlin has, and Java is getting it. Everybody
is still finding out what it is like in large programs. The works are in [Credits](../../CREDITS.md).

**Next:** [Transactions](transactions.md) · **Before:** [Ownership](ownership.md)
