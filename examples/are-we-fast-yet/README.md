# Are We Fast Yet

*An example. For whoever wants to see how fast ManyTalk is, or to read programs of some hundred lines in it. You need a checkout of the
[repository](../../README.md); the downloads don't have this folder. New to ManyTalk: [Learn](../../docs/README.md#learn) comes first.*

"Are We Fast Yet" is a comparison of language implementations by Stefan Marr, Benoit Daloze and Hanspeter Mössenböck
([paper](https://doi.org/10.1145/2989225.2989232), [repository](https://github.com/smarr/are-we-fast-yet)): fourteen programs, written as alike as possible
in every language. This folder has them for ManyTalk.

## Compared with Pharo

On one core, **ManyTalk takes 18.9 times as long as Pharo 14**: the geometric mean of the twelve programs that are that comparison's own. The best
case takes 5 times as long, the worst 35. Measured on 2027-01-01 on a Mac with an M4 Max, both with their compilers to machine code, nothing else running:

| Program | ManyTalk | Pharo | times as long |
|---|---:|---:|---:|
| `Json` | 3,256 ms | 620 ms | 5.3 |
| `Storage` | 1,273 ms | 95.6 ms | 13.3 |
| `Havlak` | 3,482 ms | 255 ms | 13.7 |
| `DeltaBlue` \* | 659 ms | 47.5 ms | 13.9 |
| `List` | 1,663 ms | 120 ms | 13.9 |
| `Bounce` | 1,455 ms | 92.3 ms | 15.8 |
| `Richards` \* | 4,874 ms | 249 ms | 19.5 |
| `Mandelbrot` | 5,650 ms | 276 ms | 20.4 |
| `CD` | 5,984 ms | 255 ms | 23.5 |
| `Queens` | 1,759 ms | 70.8 ms | 24.8 |
| `Sieve` | 3,719 ms | 142 ms | 26.2 |
| `Towers` | 2,114 ms | 73.7 ms | 28.7 |
| `NBody` | 7,663 ms | 245 ms | 31.3 |
| `Permute` | 3,689 ms | 106 ms | 34.9 |

Each figure is the median of at least 21 runs that were counted. \* These two aren't that comparison's own programs ([below](#richards-and-deltablue-are-other-texts)), and
not in the mean. The
[record](../../crates/mt-conformance/benches/RESULTS.md) has the lowest and highest figures, the versions, and the rule that was written before the first
number.

**Is our text fair to Pharo?** We ran the comparison's own Smalltalk programs on Pharo beside ours, on another Mac. Over the twelve, Pharo needs 0.97 times as long
for our text as for theirs, so the figure above isn't made by our port. Single programs differ: our `List` takes Pharo 21 % longer than theirs, and our
`CD` 22 % less.

**Why so much?** Mostly because ManyTalk's compiler is young. By samples and by rough trials, 40 to 50 % of the time goes into leaving machine code for
basic operations such as reading an element of an Array, looking the method up again, and coming back. Calculating with floating-point numbers makes an object for each
result. Pharo's compiler has had many years for all of that.

**What will stay.** ManyTalk checks at each access who may touch an object, can take back what a transaction has written, and can interrupt every program
anywhere. We estimate that this costs 10 to 15 % once the compiler does its part, and the way in which ManyTalk records each call costs more. So it will probably
never be as fast as Pharo on one core, and that isn't the goal. It is made for programs that use many cores safely.

**What comes next:** five steps that remove the largest detours. We expect about 6 times as long as Pharo after them; that is an estimate, and this page will
have the measurement. Further steps have no date, because other things on the [roadmap](../../docs/maintain/roadmap.md) help programs more.

## Run one

```sh
target/release/manytalk run --project examples/are-we-fast-yet --no-step-limit --parallel \
    --eval "AwfyHarness run: 'Queens 3 100'"
```

That runs `Queens` three times, each time with the size 100, and checks each result. A wrong one ends the run with an error. The lines are
those of "Are We Fast Yet":

```text
Starting Queens benchmark ... 
Queens: iterations=1 runtime: 216369us
Queens: iterations=1 runtime: 216140us
Queens: iterations=1 runtime: 212081us
Queens: iterations=3 average: 214863us total: 644590us

Total Runtime: 644590us
```

`us` are microseconds. These come from a machine that was busy with other things, and yours will differ. After them stands what `run:`
answers, the total again.

- `--parallel` compiles to machine code. Without it, ManyTalk's reference executor interprets the program, which is much slower.
- `--no-step-limit` lifts the limit that an expression has otherwise. The larger sizes need it.
- To start often without building each time, build once: `build --project examples/are-we-fast-yet` writes
  `examples/are-we-fast-yet/build/AreWeFastYet.mtimage`, and `run --image` takes it.

All programs with a small size, as tests: `target/release/manytalk test --project examples/are-we-fast-yet`.

## The programs

| Program | Size measured with | What it shows |
|---|---|---|
| `DeltaBlue` | 12000 | Keeps constraints between variables true. Sends to objects of several classes, lists. *Not that comparison's own program: see below* |
| `Richards` | 100 | Simulates the kernel of an operating system. Sends to objects of several classes, small changes of state. *Not that comparison's own program: see below* |
| `Json` | 100 | Reads a JSON text character by character. Strings, objects of several classes |
| `CD` | 250 | Finds aircraft that come too close. Many small objects, a search tree, floating-point numbers |
| `Havlak` | 1500 | Finds the loops in a control flow graph. Collections, objects that point to each other |
| `Bounce` | 1500 | Balls in a box. Sends to small objects, and their variables |
| `List` | 1500 | Takeuchi's function on lists. Recursion, linked objects |
| `Mandelbrot` | 500 | The fractal. Floating-point arithmetic in loops |
| `NBody` | 250000 | Planets that move. Floating-point numbers in the variables of objects |
| `Permute` | 1000 | Every order of seven elements. Recursion, an Array |
| `Queens` | 1000 | Eight queens on a chess board. Loops, Arrays, leaving a loop early |
| `Sieve` | 3000 | Prime numbers. Loops that store into an Array |
| `Storage` | 1000 | A tree of Arrays. Making and collecting objects |
| `Towers` | 600 | The towers of Hanoi. Recursion, linked lists |

The sizes are those of that comparison's `rebench.conf`. For CD, Havlak, Mandelbrot and NBody the size changes what is computed, and results
are known for some sizes only; the program says so if yours isn't one.

## Richards and DeltaBlue are other texts

For the licence of these two, "Are We Fast Yet" refers to a page that we could not read. Ours are ported from the Smalltalk
versions in Sun's Strongtalk release instead ([LICENSES.md](LICENSES.md#richards-and-deltablue)). The algorithm is the same, the text is not, and
DeltaBlue's two tests do another amount of work. So their times **do not belong beside that comparison's figures**: its first rule is that a
program is the same in every language. Beside the same text on another Smalltalk they are as fair as the others.

## What the port changed

"Are We Fast Yet" [asks](https://github.com/smarr/are-we-fast-yet/blob/master/docs/guidelines.md) that programs stay as identical as possible: the same
methods, the same collections, no use of the system's own. The port keeps that. The programs bring their collections along (`AWFY-Core`),
and we use those, not ManyTalk's.

| Where | Changed | Why |
|---|---|---|
| Everywhere | A variable that changes is declared with `var` | ManyTalk's temporaries get their value once |
| Everywhere | Classes have a prefix: `CdNode`, `HavlakBasicBlock`, `AwfyBall`, `SomVector`; class-side names begin with a small letter | Names are for the whole image, and some are taken |
| Everywhere | Class-side factories that only pass their arguments on became `new` and an `initialize…` method; `ifNil:` became `isNil ifTrue:` in places | The style here. The same objects are made, with one send less for each |
| CD | `CdVector2D`, `CdVector3D`, `CdCallSign`, `CdAircraft`, `CdMotion` and `CdCollision` are value classes | They never change, and the comparison's guidelines ask to say so. The constants `horizontal` and `vertical` must be values |
| CD | Slips are repaired in code that the benchmark never reaches: removing from the tree, and aircraft that disappear | They would have failed. A test covers the removing |
| Json | The three literals exist once in each process, not once in all | A constant that all processes share can only hold what never changes, by its class |
| Json, `AWFY-Core` | Methods that no program uses are left out: `getOne:`, `keys`, `readFrom:` and a few like them | Nothing would run them |
| Harness | `run:` takes one String; the clock is `SystemClock continuousMicros` | ManyTalk's command line passes an expression |
| Richards | The function of a task is a method of its class, as in Strongtalk's text. Its unused variant with blocks is left out | It is never called |
| Richards, DeltaBlue | The class variables that change, `TheBench` and `CurrentMark`, exist once in each process | A class variable is a constant otherwise. Reading one of these is a send, so it costs more than reading a variable |
| Richards | The four methods that make a task share one, `addTask:…` | They were alike but for the class |
| DeltaBlue | `SomVector` and `SomIdentityDictionary` instead of `OrderedCollection`, `SortedCollection` and `Dictionary` | The rule above: no collections of the system's |
| DeltaBlue | `DbStrength` is a value class | It never changes |
| DeltaBlue | The tests print and time nothing. They set a new value where the original only ran the plan, and check every variable | A benchmark needs a result that can be wrong |
| DeltaBlue | Left out: constraints from source text, the mouse, printing | The tests don't use them |

## With its own tool

[ReBench](https://github.com/smarr/ReBench), the tool of that comparison, can drive the harness. In a `rebench.conf`, with an image built before:

```yaml
benchmark_suites:
  manytalk:
    gauge_adapter: RebenchLog
    command: "run --image examples/are-we-fast-yet/build/AreWeFastYet.mtimage --no-step-limit --parallel --eval \"AwfyHarness run: '%(benchmark)s %(iterations)s'\""
```

## Licences

Every program has an author and a licence: [LICENSES.md](LICENSES.md).
