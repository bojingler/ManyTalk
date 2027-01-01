# The library

*Use. For whoever writes ManyTalk, and looks for the class or the message to take. Learn it first:
[the eleven steps](../README.md#learn). How classes and methods are written: [the language](language.md).*

What a program finds in the image, by what you want to do. Each page shows its rules by examples that run as they stand: what the workspace answers is
behind `=>`, and `…` stands for more text.

```smalltalk
{ #(3 1 2) sorted. 10 / 4. 'pen' asUppercase. (Json parse: '{ "pens": 3 }') at: 'pens' }
"=> #(#(1 2 3) (5/2) 'PEN' 3)"
```

## Everyday

| You want to | Look at |
|---|---|
| keep several things together, search, sort, count | [Collections](library/collections.md) |
| choose between `OrderedCollection`, `Array`, `Set` and `Dictionary` | [which one for what](library/collections.md#which-one-for-what) |
| calculate, round, print and read numbers | [Numbers](library/numbers.md) |
| calculate with money | [money](library/numbers.md#money) |
| take text apart and put it together | [Text and streams](library/text-and-streams.md) |
| read and write JSON | [JSON](library/text-and-streams.md#json) |
| handle an error, tidy up, go on after it | [Exceptions](library/exceptions.md) |
| make an error of your own | [a class of your own](library/exceptions.md#a-class-of-your-own) |
| measure time, wait, get the date | [Time](library/time-and-randomness.md#time) |
| draw a number, shuffle a list | [Randomness](library/time-and-randomness.md#randomness) |
| keep something in a file | [Files](library/files-and-network.md#files) |
| talk to another program | [Connections](library/files-and-network.md#connections) |
| ask an object or a class what it is and what it can do | [Reflection](library/reflection.md) |
| show something while the program runs | `Transcript show: 'done'; cr` |
| test | [step 10](../learn/10-your-own-application.md#test-it), and [`manytalk test`](cli.md#test) |

## Several things at once

Not sure which? [Which one do I take?](library/which-one.md) compares them.

| You want to | Look at |
|---|---|
| start something and get its result later | [Futures and tasks](library/futures.md) |
| do the same for each element of a list | [Parallel collections](library/parallel-collections.md) |
| start different things that belong together | [TaskScope](library/task-scope.md) |
| take whichever result comes first | [`nextSettled`](library/task-scope.md#whichever-comes-first) |
| give a child something that you own, or a part of it | [Plans](library/plans.md) |
| decide in advance about a child's error | [Answer plans](library/answer-plans.md) |
| decide about it when it happens | [choices for another process](library/exceptions.md#choices-for-another-process) |
| let some work go before other work | [Priority and pool](library/futures.md#priority-and-pool) |
| change several shared things together, or none | [Transactions](library/transactions.md) |
| keep a state that many processes use | [Shared collections](library/shared-collections.md), or [Actors](library/actors.md) |
| compute elements only when somebody reads them | [`Generator`](library/collections.md#elements-on-demand) |
| see what waits, how much memory is in use, which version of Unicode there is | [Looking at the running program](library/runtime-diagnostics.md) |

## What isn't there

ManyTalk is young, and its library is small. Somebody who comes from another Smalltalk misses these most:

| Missing | Instead |
|---|---|
| dates, times of day, time zones | [milliseconds](library/time-and-randomness.md#time) |
| files anywhere, a path, the environment | [one directory](library/files-and-network.md#files) that the start of the program grants |
| a client for HTTP, databases, processes of the system | [a connection](library/files-and-network.md#connections) of bytes |
| windows and graphics | [the browser tools](web-tools.md) are made of HTML |
| regular expressions | [`match:`](library/text-and-streams.md#strings), and streams |
| an order of words for a language, such as `ä` beside `a` | |
| `Semaphore`, `Mutex`, `fork`, `Delay` | the second table above |

The [compatibility plan](compatibility-plan.md) goes through the differences one by one.

## Where the rest is

These pages are for what programs need. The browser shows every class with its comment: **Package ▾**, then **Find class…**. The packages are named after what
they hold:

| Packages | |
|---|---|
| `Kernel-Collections`, `Kernel-Numbers`, `Kernel-Text`, `Kernel-Values`, `Kernel-Objects`, `Kernel-Exceptions` | for every day |
| `Kernel-Concurrency`, `Kernel-Structured`, `Kernel-Actors`, `Kernel-Transactions`, `Kernel-Shared`, `Kernel-Ownership`, `Kernel-Transfer` | for several things at once |
| `Web-Server` | JSON, files, clocks and connections, beside the tools' own server |
| `SUnit` | tests |
| `System`, `Kernel-Compiler`, `Kernel-Processes`, `Kernel-Closures`, `Web-Tools`, `Web-Assets`, `Mcp-Server` | the tools and the runtime. A program rarely needs them |
| `Conformance-…`, `Examples-ProgrammingModel`, `…-Tests` | the kernel's tests and examples. Don't build on them |
