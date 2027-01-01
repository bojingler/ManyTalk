# Looking at the running program

*Library reference. For whoever wants to know what the program is doing: why it waits, how much memory it takes, who has an object. In the browser the
tabs [Processes, Regions and System](../web-tools/looking-inside.md) show the same with words beside it.*

`RuntimeDiagnostics` answers questions about ManyTalk itself. Here a task has a name, sleeps, and is looked at meanwhile:

```smalltalk
| task row |
task := Task execute: [
    Processor activeProcess name: 'printer'.
    SystemClock sleepMillis: 5000 ].
SystemClock sleepMillis: 200.
row := RuntimeDiagnostics processes detect: [ :each | (each at: 2) = 'printer' ].
task cancel.
{ row at: 2. row at: 4. row at: 5 }
"=> #('printer' #waiting #sleep)"
```

Each answer is an `Array`, or an `Array` of them, whose places have a fixed meaning. This page names the places that one looks for most. The comment of each
method names all: select `RuntimeDiagnostics` in the browser, and then **class**.

## What you want to know

| The question | Ask | Look at |
|---|---|---|
| What runs, and what does it wait for? | `processes` | 2 the name, 4 `#running`, `#runnable` or `#waiting`, 5 what it waits for, 6 how many steps it has done |
| Who waits for whom? | `waitChains` | for each chain 1 its links, 2 `true` if it goes in a circle: then none of them ever goes on |
| How many workers are there, and how many are busy? | `workers` | 1 `#parallel` or `#reference`, 2 how many, 3 how many work now |
| Does an actor keep up? | `actors` | 1 the name, 4 how many messages wait, 7 how many it has done, 8 how many of these failed |
| Do my transactions get in each other's way? | `transactions` | 1 how many have ended well, 2 how often one had to begin again |
| To whom does this object belong? | `ownerOf: anObject` | 1 `#process`, `#actor`, `#shared`, `#value` and so on, 2 the process |
| What is lent at the moment? | `leases` | 1 `#exclusive`, `#readOnly` or `#allocation`, 4 the process that has it |
| How much memory is in use? | `collectGarbage`, then `collections` | 4 what was still needed, in words of eight bytes |
| How long do collections stop the program? | `collections` | 1 how many, 2 all their milliseconds, 3 the longest |
| Does memory run out? | `lowSpace` | 1 `#normal`, `#low` or `#critical` |
| Can this run be repeated? | `seed` | the number for `--seed` |
| Which letters does ManyTalk know? | `unicodeVersion` | a text, such as `'18.0.0'`: [letters beyond A to Z](text-and-streams.md#letters-beyond-a-to-z) |

Give your processes names, with `Processor activeProcess name: 'printer'`, and your actors, with `spec name:`. Without one
`processes` shows `nil`, and you have only its number.

## Do transactions repeat too often?

```smalltalk
| cell before after |
cell := SharedStorage size: 1 initial: 0.
before := RuntimeDiagnostics transactions.
(1 to: 4) parallelDo: [ :i |
    1000 timesRepeat: [ Transaction atomic: [ cell at: 1 put: (cell at: 1) + 1 ] ] ].
after := RuntimeDiagnostics transactions.
{ cell at: 1. (after at: 1) - (before at: 1). (after at: 2) - (before at: 2) }
"=> #(4000 4000 1352), for example"
```

4000 transactions, and 1352 times one had to begin again, because all four want the same place. The result is right in any case. But if the second number
comes near the first, much work is done twice: let each process count for itself and add up at the end, or take an [actor](actors.md).

## How much memory does it take?

```smalltalk
| list |
list := Array new: 1000000.
RuntimeDiagnostics collectGarbage.
(RuntimeDiagnostics collections at: 4) * 8 // 1000000
"=> 10, for example"
```

That is in megabytes: eight for the list, and two for the program and ManyTalk's own classes. `collectGarbage` throws away at once what nobody needs any more. ManyTalk does
so by itself, so a program never has to send it. It is for measuring.

## Good to know

- **Look, but don't decide by it.** These are observations of one moment, and a moment later they are others. A program whose result depends on them gives another
  one each time. To wait for a process, use its `value`. To know whether an actor is done, ask it.
- Whoever waits at a [`SharedQueue`](shared-collections.md#sharedqueue-one-after-the-other) waits for a `#change`. Its wait chain ends there: anybody who has the queue may make it.
- **Looking costs something.** Some of the questions stop all processes for a moment. Once a second is fine, in a loop it isn't.
- The places may get more with a new version. Those that are there keep their number.
- What others are doing you see as numbers and names, never the contents of their objects.

**See also:** [Time](time-and-randomness.md#time) for measuring, [Reflection](reflection.md) for what an object and a class can tell about themselves, and
[the options](../cli.md#executors-seeds-and-the-clock) for workers and seeds
