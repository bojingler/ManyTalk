# Futures and tasks

*Library reference. Learn it first: [4. Several things at once](../../learn/04-several-things-at-once.md).
Exact rules: [specification §9](../../../spec/foundation_specification.md).*

*This page is a beginning: what isn't here may exist all the same. Not covered yet: handing on the right to cancel.
Choosing for a child at its error: [Answer plans](answer-plans.md).*

A block that runs in a process of its own, independent of the one that started it.

```smalltalk
| a b |
a := [ 1 to: 3 do: [ :i | Processor yield ]. 20 ] future.
b := [ 22 ] future.
a value + b value
"=> 42"
```

## Starting

| Message | Answers | |
|---|---|---|
| `aBlock future` | a `Future` | starts the child and goes on at once |
| `aBlock futureUnder: aPlan` | a `Future` | the plan gives the child copies of `var` temporaries ([plans](plans.md)) |
| `Task execute: aBlock` | a `Task` | the same with a control handle: `cancel` stops the child, `observation` is its `Future` |

## Waiting

| Message | What it does |
|---|---|
| `value` | waits, then answers the result or signals the child's failure, as often as you ask |
| `awaitOutcome` | waits, then answers success, failure or cancellation as an object, and signals nothing |

A `Future` may go to any process. A `Task` belongs to the process that made it.

## What crosses

Only values and shared objects do. A block that takes an object of yours along is refused with `BoundaryViolation` before the
child exists. A result that belongs to the child is refused in the same way, at `value`, for several processes may ask for it:
answer a value, or a copy that can't change.

```smalltalk
[ OrderedCollection new ] future value
"=> BoundaryViolation: …"
```

`[ self compute ] future` fails for the same reason in nearly every method:
[Work over a receiver](../../understand/programming-model/work-over-a-receiver.md) has the forms to write instead.

## Errors

| Error | When |
|---|---|
| the child's own error | its class [declares how it crosses](../language/classes.md#exceptions-that-cross); most of ManyTalk's own do |
| `IndependentFailure` | any other failure of the child, with a description |
| `ProducerCancelled` | the child was cancelled |
| `BoundaryViolation` | something can't cross, see above |

## Waiting for a time

`SystemClock sleepMillis: 200` parks the calling process for 200 ms, and never less.

```smalltalk
| start |
start := SystemClock monotonicMillis.
SystemClock sleepMillis: 200.
SystemClock monotonicMillis - start >= 200
"=> true"
```

Under `manytalk test` with the reference executor nobody waits: the clock moves on as soon as nothing else can run. So a
test with a sleep in it ends at once, and repeats exactly.

On Windows a sleep ends through a high-resolution timer, not with the system's tick of about 15.6 ms. A sleep of 1 ms lasts
about 2 ms there.

## Priority and pool

If more processes want to run than there are [workers](../cli.md#executors-seeds-and-the-clock), a priority says who goes first. There are three:
0 for work that can wait, 1 for ordinary work, and 2 for what somebody is waiting for. A child has its creator's. Whoever has made a `Task` may change that one's:

```smalltalk
| report |
report := Task execute: [ (1 to: 1000) inject: 0 into: [ :sum :each | sum + each ] ].
report priority: 0.
{ report value. Processor activeProcess priority }
"=> #(500500 1)"
```

- **A priority is no order.** Work of priority 0 goes on too, only later. And with a free worker everything runs at once. If one thing must happen before
  another, wait for it.
- A `Future` has none. Take a `Task`, or start the future in a task that has the right one. The children of a [task scope](task-scope.md) run with the one of
  whoever opened it.
- An [actor](actors.md) gets its priority when it is made: `ActorSpec build: [ :spec | spec priority: 2 ]`.
- Anything but 0, 1 and 2 is `InvalidPriority`, and for an actor `InvalidArgument`.

**A pool is a group of workers.** Ordinarily there is one, `#default`. If long calculations mustn't take all workers from the rest, give them a second one. Start the
program with `--secondary-pool 2`, say, for two more workers, and name it:

`Task execute: [ … ] on: #secondary`, or `spec pool: #secondary` for an actor.

What a child starts stays in its pool. Without the option there is no second pool, and ManyTalk says so at once:

```smalltalk
Task execute: [ 6 * 7 ] on: #secondary
"=> InvalidArgument: no secondary pool is configured (manytalk --secondary-pool N)"
```

## In a test

`Checkpoint reach: #name` names a point in the code. A `ScheduleScript`, installed with `runSchedule:during:` of `TestCase`,
forces an order between such points. `manytalk test --seed N` repeats a run, and `--seeds 1..100` tries many. If every process
waits, the run ends with `deadlock: parked at #x waiting for #y`. `Kernel-Tests/SchedulerTest.class.st` in `corpus/` is a
worked example.

**See also:** [Which one do I take?](which-one.md), [TaskScope](task-scope.md), [Parallel collections](parallel-collections.md), [Plans](plans.md)
