---
name: testing
description: >-
  Writing and running SUnit tests for a ManyTalk application: TestCase subclasses in a test
  package, the assertions (assert:equals: takes the expected value first), run_tests in the live
  image as the quick check, manytalk test --project . from the files as the authority before a
  commit, seeds and schedule scripts for concurrent tests, and how to read a failure's outcome,
  message and stack. Use when writing, running or debugging tests, when run_tests and manytalk
  test disagree, or when a test fails, errors, skips or parks.
---

# Testing a ManyTalk application

The kernel ships a small SUnit (the package `SUnit`): `TestCase`, `TestResult`, `TestRunner`,
`TestFailure` and `TestSkipped`. An application's tests are `TestCase` subclasses in a test package
of its own, and there are two ways to run them; both matter:

- `run_tests` runs them **in the live image** the plugin's server holds: quick, each test's
  outcome with its message and stack, against what the image holds now, saved or not.
- `manytalk test --project .` runs them **from the files**, in an image built afresh, one fresh
  process per test: the authority before a commit.

The loop around them (orient, change through the code tools, evaluate, review the diff) is
`manytalk:workflow`; futures, tasks, scopes and actors are `manytalk:concurrency`; a test that
hangs or parks is read with `manytalk:diagnostics`.

## 1. Where tests live

```text
src/Shapes/                             the application package
src/Shapes-Tests/package.st             Package { #name : #'Shapes-Tests',
                                                  #requires : [ #Shapes, #SUnit ] }
src/Shapes-Tests/ShapesTest.class.st    a test class
```

- A test package is an application package like any other: a directory of the sources root whose
  `package.st` requires the package it tests and `SUnit`, so that both load first. Create it with
  `define_package` and its classes with `define_class` (`manytalk:workflow`).
- A test class is a subclass of `TestCase`. Every instance-side method whose selector begins with
  `test` and takes no argument is a test. Each test runs on a fresh instance: `setUp` before it,
  `tearDown` after it on every exit — a failure, an error, a skip and a cancel included.
- Both runners name a test `Package.Class>>selector`, for example
  `Shapes-Tests.ShapesTest>>testArea`, and run them sorted by that name. Never let one test depend
  on another having run.
- By convention tests are in the category `tests`, `setUp` and `tearDown` in `running`, helpers
  in `support`.

```tonel
"The shapes' areas, their equality as values and what a square refuses."
Class {
	#name : #ShapesTest,
	#superclass : #TestCase,
	#instVars : [ 'square' ],
	#category : 'Shapes-Tests'
}

{ #category : #running }
ShapesTest >> setUp [
	square := Square side: 3
]

{ #category : #tests }
ShapesTest >> testArea [
	self assert: 9 equals: square area
]

{ #category : #tests }
ShapesTest >> testEqualityIsByValue [
	self assert: (Square side: 3) equals: square.
	self deny: (Square side: 4) = square
]

{ #category : #tests }
ShapesTest >> testSideMustBeANumber [
	self should: [ Square side: $a ] raise: ValueConstructionError
]

{ #category : #support }
ShapesTest >> assertSquare: aShape [
	self assert: aShape isSquare description: aShape printString, ' is not a square'
]

{ #category : #tests }
ShapesTest >> testRectanglesOfEqualSidesAreSquares [
	self assertSquare: (Rect width: 4 height: 4).
	self deny: (Rect width: 4 height: 5) isSquare
]
```

A shared superclass: `run_tests` (and `TestRunner runAll`) skip a class whose class-side
`isAbstract` answers true (`^ self == ShapeContractTest`), but `manytalk test` does not ask it and
runs a superclass's own `test…` methods on the superclass too. Keep `test…` methods in concrete
classes, or make them pass on the superclass as well; helpers alone are safe anywhere.

## 2. Assertions

| Message | Fails unless | Its message when it fails |
|---|---|---|
| `assert: aBoolean` | true | `Assertion failed` |
| `assert: aBoolean description: aString` | true | `aString` |
| `assert: expected equals: actual` | `expected = actual` | `Expected <expected> but was <actual>`, with the classes where the two print alike |
| `deny: aBoolean`, `deny:description:` | false | `Denial failed`, or the description |
| `should: aBlock`, `shouldnt: aBlock` | the block answers true, false | as `assert:`, `deny:` |
| `should: aBlock raise: anException` | the block signals it (a class or a set, `ZeroDivide, MessageNotUnderstood`) | `Expected <it> to be signalled` |
| `shouldnt: aBlock raise: anException` | the block does not signal it | `Did not expect <it> to be signalled` |
| `fail`, `fail: aString` | never | `Fail`, or the text |
| `skip: aString` | — | the test is **skipped** with the reason |

- **The expected value comes first** in `assert:equals:`, so the message reads right:
  `self assert: 9 equals: square area`. (Pharo's `assert:equals:` takes the actual value first;
  here the parameters are named `expected` and `actual`.) It prints both operands only when it
  fails, so comparing large objects costs nothing while the test passes.
- **An Array is compared with an Array**: `self assert: #(1 2) asArray equals: answer`, or `{ 1. 2 }`.
  A bare `#(1 2)` is a value and equals no Array; the failure then names the two classes.
- A failed assertion signals `TestFailure` and `skip:` signals `TestSkipped`: both are
  `Exception`s, not `Error`s, so a handler for `Error` inside the test never swallows them. Every
  other exception that leaves the test is an **error**. A failed assertion in a child process of the
  test counts as one in the test (section 7).
- `skip:` is for a test that cannot run here and must not pass vacuously; a skip is neither a pass
  nor a failure.
- There is no `assert:closeTo:`, `should:raise:withExceptionDo:`, expected-failure list or per-test
  time limit in this SUnit. Compare floats with `self assert: (x - 0.3) abs < 1.0e-9`, and catch
  an exception yourself to look at it: `[ … ] on: ZeroDivide do: [ :e | e return: e messageText ]`.

What each assertion says, run outside any runner (a `TestCase new` answers them as a test would):

```smalltalk run
| test messageOf |
test := TestCase new.
messageOf := [ :block |
	[ block value. #passed ] on: TestFailure, TestSkipped do: [ :e | e return: e messageText ] ].
{ messageOf value: [ test assert: 3 + 4 equals: 8 ].
  messageOf value: [ test deny: 3 < 4 ].
  messageOf value: [ test should: [ 1 / 0 ] raise: ZeroDivide ].
  messageOf value: [ test should: [ 1 / 1 ] raise: ZeroDivide ].
  messageOf value: [ test skip: 'needs a later release' ] }
"=> #('Expected 7 but was 8' 'Denial failed' #passed 'Expected ZeroDivide to be signalled' 'needs a later release')"
```

## 3. The two runners

| | `run_tests` (MCP tool) | `manytalk test --project .` (shell) |
|---|---|---|
| Runs | in the live image, in a workspace's evaluator | in an image built afresh from the files |
| Sees | what the image holds: unsaved changes, leftovers | the project's files and the kernel, nothing else |
| Each test | isolated in a task of its own, under a time limit (10 s) | in a fresh logical process, per seed |
| Executor | the server's (the plugin's: the reference executor; `serve --mcp`: the parallel one), real-time sleeps | the reference executor with seeds, sleeps on a virtual clock; or `--parallel` |
| Schedule scripts | the test is **skipped** (they would steer the whole served image) | run, deterministically per seed |
| Answers | counts and each test's outcome, message and stack | one line per test and a summary; exit status 1 on a failure |
| Use it | after every change, to iterate | before a commit, and whenever the two disagree |

**Iterate with `run_tests`, prove with `manytalk test`.** When `manytalk test` fails where
`run_tests` passed, the image held something the files do not — a method installed by
evaluation (listed by `image_info` as not written), a removal whose file stayed, state an earlier
test left — or the test depends on real time (section 5). Trust the files.

## 4. `run_tests` in the live image

Arguments: `workspace` (required: open one with `open_workspace`), and optionally:

- nothing else — every test class of the application's packages;
- `package` — the test classes of that package (a kernel package's too); `class` — one class
  (with `package`, it must be in it); `selector` — only the tests of that selector, within what
  the rest selects; `kernel: true` — every kernel test besides the application's (over 4 000:
  slow, and many fail here by design, below);
- `timeoutSeconds` — each test's limit, 10 by default: a test past it is cancelled and reported
  as an error naming the limit, and the run goes on.

The reply's text, then `structuredContent`:

```text
4 tests: 1 passed, 1 failed, 1 errors, 1 skipped in 10412 ms (each test limited to 10000 ms)
FAILED Shapes-Tests.ShapesTest>>testArea: Expected 9 but was 10
  in ShapesTest >> testArea
ERROR Shapes-Tests.ShapesTest>>testParks: the test passed its limit of 10000 milliseconds and was cancelled
SKIPPED Shapes-Tests.OrderTest>>testSecondFirst: schedule scripts steer every process of a served image: run this test with manytalk test --project
```

```text
{ passed, failed, errors, skipped, selected, listed, unlisted, limitMillis, millis,
  tests: [{ name, outcome, message, stack, millis }], note? }
```

`outcome` is `passed`, `failed`, `error` or `skipped`; `stack` is an array of frames as text
(section 6), null for a pass, a skip or a test ended at its limit. The tests that did not pass
come first; at most 1 000 are listed, the rest counted in `unlisted` (narrow the selection to see
them). `note` says why a selection is empty (no test package yet, or no project). A name that
selects nothing is a `notFound` error naming the fix.

- **Isolation and hygiene.** Each test runs as the only child of a task scope of its own, which
  settles what the test left structured (scopes, parallel collections, leases) before its outcome
  is recorded. Between tests the runner restores what `manytalk test` restores: a schedule script
  the test installed is uninstalled, the Transcript is flushed.
- **What it does not isolate**: global state and class-side `var` bindings a test changed; a
  `Task`, a plain future or an actor a test started (they outlive it); methods a test installed —
  all stay in the live image for the next test and the next call. A test that depends on what an
  earlier test or call left may pass here and fail in `manytalk test`, or the reverse.
- **Skipped here, run there**: a test that calls `runSchedule:during:` is skipped with the reason
  above; `manytalk test` runs it.
- **Kernel tests**: many need `manytalk test`'s fresh process, and their failures in a live image
  are expected. Run your application's tests; leave `kernel` alone unless you mean it.
- **Limits and stopping.** The whole run is bounded too (1 500 s on stdio); a run so ended, or
  cancelled with `cancel_evaluation` (its pid is the workspace's evaluation in the `evaluations`
  view of `diagnostics`), answers a tool error with its partial counts. Cancelling the request in
  Claude Code cancels the run; `close_workspace` does too. A test whose `tearDown` itself hangs
  keeps the workspace's evaluator busy until `close_workspace`.
- **One run at a time**: a workspace runs one call at a time (an `evaluate` there waits), and two
  runs in two workspaces share the image's global state.

The progress a long run reports, the reply's bounds and more cases are in
[references/runners.md](references/runners.md): read it for an unexpected reply or a long run.

## 5. `manytalk test --project .` from the files

Run in the project's directory. It builds the project's image afresh (its build messages on
standard error), runs the tests of the application's packages, one line each, and a summary:

```text
Shapes-Tests.ShapesTest>>testArea ... ok
Shapes-Tests.ShapesTest>>testErrs ... ERROR: [seed 1] Unhandled MessageNotUnderstood: Message not understood: frobnicate
Shapes-Tests.ShapesTest>>testFails ... FAIL: [seed 1] Expected 10 but was 9
Shapes-Tests.ShapesTest>>testParks ... ERROR: [seed 1] deadlock: process 10 awaiting #never
Shapes-Tests.ShapesTest>>testSkips ... skipped: needs a later release
transcript:
hello from a test
5 tests: 1 passed, 1 failed, 2 errors, 1 skipped (0.412 s, seed 1)
```

Exit status 0 when every test passed or skipped, 1 when one failed or erred or no test matched.

| Option | What it does |
|---|---|
| `--filter <text>` | only the tests whose `Package.Class>>selector` contains the text; repeatable, any match runs |
| `--seed <n>` | the seed (1 by default): every scheduling decision of the reference executor |
| `--seeds <a>..<b>` | every seed of the range, the worst outcome counted; a line ends `[20 seeds, 0.281 s]` |
| `--parallel`, `--workers <n>` | the parallel executor (a seed only labels a repetition); 10 s per test |
| `--timeout <seconds>` | the wall-clock limit of one test (`timeout after 3 s (process 9 runnable)`) |

- **The reference executor sleeps on a virtual clock**: a sleep ends as soon as nothing else can
  run, so a test never waits for it, and the clock does not advance across it —
  `SystemClock monotonicMillis` reads the same before and after a `SystemClock sleepMillis: 5000`.
  A test that asserts elapsed time fails here and passes under `--parallel` and `run_tests`: do
  not assert time; synchronise on values (a future's `value`, a checkpoint).
- **A test that parks forever** is an error, `deadlock: …`, under either executor; one that spins
  ends at `--timeout` (or the step budget). Read the parked state in the live image with
  `run_tests` and `diagnostics` (`manytalk:diagnostics`).
- The tests' Transcript output is printed under `transcript:` before the summary; a line
  `leftover turns: …` after it reports actor turns that outlived their test, never a failure.

## 6. Reading a failure

- **The outcome** says what kind: `failed` — an assertion; `error` — any other exception, a test
  cancelled at its limit, a deadlock or a timeout; `skipped` — `skip:` (or a schedule script in a
  served image).
- **The message**: the assertion's text (`Expected 9 but was 10`, your description), the error's
  message, or the limit. For a child of the test it says which: `in child 2: Expected 9 but was 10`
  (section 7). `manytalk test` names a message that was not understood (`Unhandled MessageNotUnderstood:
  Message not understood: frobnicate`). `run_tests` shows only the class of an error without a text of
  its signaller's (`#MessageNotUnderstood`); evaluate the failing statement in a workspace to see it.
- **The stack** (`run_tests` only): the logical frames from the failure outward to the test
  method, innermost first, the signal's and `TestCase`'s assertion frames left out, at most 20. For an
  assertion in a child they begin where the scope or the collection failed in the test:

  ```text
  FAILED Shapes-Tests.ShapesTest>>testHelperFails: Expected 1 but was 9
    in [] in ShapesTest >> checkArea:
    in Array >> do:
    in ShapesTest >> checkArea:
    in ShapesTest >> testHelperFails
  ```

  `[] in` marks a block; the class is the receiver's. Frames name no position in the source:
  read the method with `method_source`.
- **To dig further**, evaluate the test's own statements in a workspace (`setUp`'s, then the
  body's) and `inspect` what they answer. Do not evaluate a case's `runCase` bare: a failed
  assertion is not an `Error`, the workspace's evaluator does not catch it, and the reply is
  `unavailable: the session's evaluator did not answer: TestFailure: …`. Wrap it:

  ```smalltalk
  [ (ShapesTest selector: #testArea) runCase. #passed ]
      on: TestFailure, TestSkipped
      do: [ :e | e return: e messageText ]
  ```

Running a test class from a doit — what `TestRunner` answers and prints — is in
[references/runners.md](references/runners.md).

## 7. Concurrent tests

A test may start futures, tasks, scopes and actors (`manytalk:concurrency`). Make it deterministic:

- **Assert in a child as in the test.** A block that runs in a child cannot use `self`, which belongs
  to the test's process: bind the class first.

  ```smalltalk
  testBothHalves
      | tests |
      tests := self class.
      TaskScope run: [ :scope |
          scope fork: [ tests new assert: 6 equals: 2 * 3 ].
          scope fork: [ tests new assert: 9 equals: 3 * 3 ].
          scope join ]
  ```

  A failed assertion there makes the test **fail**, `in child 2: Expected 9 but was 8`: the number is
  the fork's position, the element's in a parallel collection. Only skips: the test is skipped.
  Anything else beside them, an `Error` in a cleanup for one: an **error**, whose message lists them all.
  Cancelled siblings do not count. Inside the test it is a `ScopeFailure` or a `CollectionFailure`
  as ever, so `should: [ TaskScope run: … ] raise: TestFailure` does not match.
- **No assertion in an `ensure:` block.** When code fails with an `Error` and its cleanup block then
  fails an assertion, the assertion replaces the error: the test **fails**, and no message says that
  there was an error (in a child, and in `manytalk test`). Assert after the `ensure:`. `tearDown` is
  safe: after an error of the test, a failed assertion or a skip there is an **error** that names both.
- **Wait on values, never on time**: `future value`, `task observation awaitOutcome`,
  `TaskScope run:`'s join. A sleep proves nothing under the virtual clock (section 5).
- **Close what you start**, in `tearDown` or an `ensure:`: close actors through their control,
  cancel tasks; prefer `TaskScope run:`, whose exit settles its children. A plain `future` that
  never ends outlives its test in a live image.
- **Seeds explore interleavings**: under the reference executor every scheduling decision comes
  from the seed, so a failure replays with `--seed <n> --filter <test>`; `--seeds 1..200` explores
  many orders, `--parallel --seeds 1..200` repeats a test on real workers.
- **A schedule script forces one order**: `Checkpoint reach: #name` marks a point (in the test or
  in application code; unless a script names it, it only lets the reference executor switch
  processes there), and `runSchedule:during:` installs a `ScheduleScript` ordering such points,
  runs the block and fails unless every point was reached. One test method per order. Such tests
  are skipped by `run_tests` and run by `manytalk test`.

```smalltalk run
| script var trace |
script := ScheduleScript named: #secondFirst.
script sequence: #(#secondReady #firstReady).
TestCase new runSchedule: script during: [ | first second |
	first := [ Checkpoint reach: #firstReady. #first ] future.
	second := [ Checkpoint reach: #secondReady. #second ] future.
	{ first value. second value }.
	trace := RuntimeDiagnostics checkpointTrace ].
trace select: [ :each | script declares: each ]
"=> #(#secondReady #firstReady)"
```

The script makes the second future pass its checkpoint before the first, under every seed and
under `--parallel` alike. (`| var trace |` declares a temporary assigned inside a block: plain
temporaries are assigned once in their own scope, `manytalk:language`.) Roles, occurrences,
waiting for a point with `Checkpoint await:` and a full test class are in
[references/schedules.md](references/schedules.md): read it before writing a scripted test.

## 8. Rules

- Assert logical facts — values, `future isCompleted`, an actor reference's `state` — never the
  `diagnostics` views or `RuntimeDiagnostics` counts, which vary with the image (spec §31,
  `manytalk:diagnostics`), and never elapsed time.
- Restore what a test changes outside itself (a class-side `var` binding, a registry) in
  `tearDown`; `run_tests` will not.
- Save before you test: `run_tests` runs what the image holds, and only a saved change is in the
  files `manytalk test` reads.
- Report a test's failure with its name, outcome, message and stack; for a seed-dependent one, the
  seed.

## 9. When something goes wrong

| What you see | What it means, and what to do |
|---|---|
| `notFound` from `run_tests` | No such package, class or test selector in the image: check the name; save the class first. |
| `0 tests` with a `note` | No test class in the application's packages: create the test package, or name a package or class. |
| `ERROR … passed its limit of 10000 milliseconds` | The test parked or spun: read it with `diagnostics` while it runs (`manytalk:diagnostics`), or give a longer `timeoutSeconds` to known slow work. |
| `SKIPPED … schedule scripts steer every process` | A scripted test: run it with `manytalk test --project . --filter <test>`. |
| passes in `run_tests`, fails in `manytalk test` | Unsaved or unwritten change, a leftover file, image state, or elapsed time: `image_info`, `git status`, section 5. |
| fails in `run_tests`, passes in `manytalk test` | State an earlier test or evaluation left in the live image, or a real-time race: rerun alone with `class` and `selector`. |
| `deadlock: …` from `manytalk test` | Every process parked: a missing answer, a script order that cannot happen, or a cycle between actors (`manytalk:diagnostics`). |
| a failure only under some seeds | A race: replay with `--seed <n> --filter <test>`, force each order with a script. |
| `unavailable: … did not answer: TestFailure` | A bare `runCase` in `evaluate`: wrap it or use `run_tests` (section 6). |
| an abstract test class's tests error in `manytalk test` | It does not ask `isAbstract`: move the `test…` methods to concrete classes (section 1). |
