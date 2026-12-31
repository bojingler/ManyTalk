# The two runners in detail

Read this for an unexpected `run_tests` reply, a long or stopped run, a `manytalk test` line you
do not recognise, or to run a test class from a doit.

## `run_tests`

**Where it runs.** In a turn of the workspace's evaluator, as an evaluation does: one call at a
time in that workspace (an `evaluate` sent meanwhile waits), while other workspaces, the browsing
tools and `diagnostics` answer at once. The `evaluations` view of `diagnostics` lists the run under
the workspace's evaluator (`session <n> evaluations`), and the `processes` view shows each test's
processes and a `TestRunner watchdog <n>` process sleeping out the test's limit.

**The selection**, in order of precedence:

| Arguments | Selected |
|---|---|
| `class` (with `package`, it must be in that package) | that class's tests; a kernel class too |
| `package` | the concrete test classes of the package; a kernel package too |
| neither, `kernel` absent or false | the test classes of the application's packages |
| neither, `kernel: true` | every test class of the image |
| `selector` with any of the above | only that selector's tests among them |

A class is a test class when it inherits from `TestCase` and its class-side `isAbstract` answers
false (only `TestCase` itself answers true unless a class says otherwise). The cases run sorted by
`Package.Class>>selector`. Refusals, before any test runs: `notFound` for a package, class or
selector that names nothing (`no test selected is named testNoSuch: name the selector of a test
method (test...)`), `badRequest` for a mistyped argument or a `timeoutSeconds` out of range. With
no test class to run the reply is an ordinary answer, `0 tests`, with a `note` saying what to name.

**Each test.** A fresh case runs as the only child of a task scope of its own, under the limit
(`timeoutSeconds`, 10 by default, at most the transport's call limit). The scope settles the test's
structured children before the outcome is recorded; a test past its limit is cancelled through a
watchdog and recorded as an error, `the test passed its limit of 10000 milliseconds and was
cancelled`, and the run goes on with the next test. A failure's stack is captured where it was
signalled. The hygiene around each test is `manytalk test`'s: before it, Level 0's predictor
starts afresh (it matters only under `--level0`); after it, a schedule script the test installed is
uninstalled, the fault-injection scope cleared and the Transcript flushed. A run cancelled while a
test runs cancels that test's task and watchdog, awaits both, and restores the same before it
answers.

**The reply.** The text lists the counts, then each test that did not pass with its message (cut
at 300 characters) and its first five frames; `structuredContent` has every listed test, a message
cut at 1 000 characters, and the whole stack (at most 20 frames). At most 1 000 tests are listed,
those that did not pass first, the passes filling the rest in run order; the JSON and the text are
bounded too, so a huge run says `N tests are counted but not listed: narrow the selection`.

**Progress.** For a request that carries a progress token the image sends `n of m tests done;
running Package.Class>>selector` as tests end. A test that runs long sends nothing meanwhile.

**Deadlines.** The call's own deadline is the per-test limit plus 30 s, renewed at each test's end,
never past a cap for the whole run (1 500 s on stdio, the server's call limit). A run that reaches
its cap, a runner that stops answering, and a run cancelled with `cancel_evaluation` or from a
browser's Processes view are answered with a tool error and the partial counts:

```text
evaluationCancelled: the test run was cancelled (cancel_evaluation or a Processes view) after 3 of
7 tests: 0 passed, 2 failed, 1 errors, 0 skipped. Narrow the selection, or run the tests with
manytalk test --project; the workspace and its objects go on
```

A test past its limit that goes on, in its cleanup (`ensure:`, `tearDown`) for one, is left 2 s
later: an error naming its process, listed in `stillRunning` with it, and the tests after it run.
One of those may fail because of what the left test still does: read `stillRunning` before such a
failure, and run the later test alone.

Cancelling the request in Claude Code ends the run with no reply; `close_workspace` cancels it and
closes the workspace.

**What stays in the image after a run.** Everything a test changed outside its scope: class-side
`var` bindings and globals, registries, objects held by class variables, methods it installed (they
show among the changes not written in `image_info`), and the processes and actors it started that
were not structured children — a `Task`, a plain future, an actor. A test that leaves a parked
process behind leaves it parked: look for it in the `processes` view.

**Why a kernel test fails here.** Many kernel tests assume the fresh, quiet process `manytalk test`
gives each test — some compare image-wide counts before and after an operation — and a live image
serving a client is neither. Their failures under
`run_tests` are expected; the kernel's tests are the release's concern, not the application's.

## `manytalk test --project .`

**What it builds and selects.** It builds `build/<Project>.mtimage` from the kernel's corpus and the
project's sources (the build's messages on standard error; a compile error fails the build and the
command), then runs every test method of the application's packages — and the tests the
application adds to kernel test classes under its extension categories —, not the kernel's.

**How each test runs.** As `(Class selector: #testX) runCase` in a fresh logical process, once per
seed. Under the reference executor (the default) one worker runs every process, every scheduling
decision drawn from the seed, sleeps ended on a virtual clock as soon as nothing else can run.
Under `--parallel` (or `--workers N`) the tests run on real workers over the shared heap, sleeps
last their real duration, and a test is limited to 10 s of wall clock unless `--timeout` says
otherwise. `manytalk test` does not ask `isAbstract`: every `TestCase` subclass's `test…` methods
run, a superclass's own on the superclass too.

**Its lines.** One per test, `Package.Class>>selector ... ` and then:

| Line ends with | Meaning |
|---|---|
| `ok` | passed |
| `FAIL: [seed 1] Expected 10 but was 9` | an assertion failed |
| `FAIL: [seed 1] in child 2: Expected 10 but was 9` | an assertion failed in a child of the test, the second fork; `in child 2 of the parallel collection` is the second element's callback |
| `ERROR: … ScopeFailure: the task scope failed: 2 child failure(s) …; in child 1: Error: no ink; in child 2: failed assertion: …` | something else failed in a child, whatever failed beside it |
| `ERROR: [seed 1] Unhandled ZeroDivide: division by zero` | another exception left the test |
| `ERROR: [seed 1] deadlock: process 10 awaiting #never` | every process was parked |
| `ERROR: [seed 1] timeout after 3 s (process 9 runnable)` | past `--timeout`, or the parallel executor's 10 s |
| `skipped: <reason>` | `skip:` |
| `ok [50 seeds, 0.387 s]` | under `--seeds`: every seed passed, with the time they took |

A failure under `--seeds` names the failing seed; replay it with `--seed <n> --filter <test>`.
Under `--parallel` a seed only labels a repetition: replaying it repeats the test, not its
interleaving.

After the lines: `transcript:` and what the tests wrote to the Transcript (drained after each
test), then the summary, `6 tests: 6 passed, 0 failed, 0 errors, 0 skipped (0.931 s, seed 1)`,
and, when actor turns outlived the seed of their test, a `leftover turns: …` report naming them —
a report, never a failure; the turns of actors your test spawned are the ones that look like a
leak.

**More options.** `--test-budget <k>` stops a test's remaining seeds in a soak once its seeds have
used k times the per-test limit (20 by default, 0 for none). `--coverage -o <file>` writes a results
file for the conformance tools; an application seldom needs it. The runtime options (`--level0`,
`--heap-limit`, `--workers`) apply as to every command.

**Exit status.** 0 when no test failed or erred; 1 when one did, when no test matched the filters,
or when the build failed; 2 for a usage error (an unknown option, `-o` without `--coverage`).

## Running tests from a doit

Running a class from a doit answers a `TestResult` and reports on the Transcript, which is what
`evaluate` shows of it. Here a kernel fixture stands in for your class: armed, one of its three
tests fails and one errs on purpose.

```smalltalk run
| result |
TestRunnerFixture arm.
result := [ TestRunner isolated runClass: TestRunnerFixture ] ensure: [ TestRunnerFixture disarm ].
{ result passedCount. result failures first value. result errors first value }
"=> FAILURE TestRunnerFixture>>#testFailsWhenArmed: armed: the fixture fails on purpose"
"=> ERROR TestRunnerFixture>>#testErrsWhenArmed: armed: the fixture errs on purpose"
"=> 3 run, 1 passed, 1 failures, 1 errors"
"=> #(1 'armed: the fixture fails on purpose' 'armed: the fixture errs on purpose')"
```

`TestRunner isolated` runs each case as `run_tests` does, in a task scope of its own;
`TestRunner new runClass:` runs the cases in the calling process instead, and `ShapesTest run`
answers the `TestResult` without a report. `run_tests` adds the limit, the hygiene and the stacks:
prefer it, and keep this for a quick look from a doit.

## Which to run when

| Situation | Run |
|---|---|
| after saving a method, to see whether it works | `run_tests` with `class` (and `selector`) |
| after a batch of changes | `run_tests` (the application's tests) |
| before a commit, after a merge, after editing files by hand | `manytalk test --project .` |
| a concurrent test, a scripted test | `manytalk test --project . --filter <Class>`, then `--seeds 1..200` and `--parallel` |
| a test that hangs | `run_tests` with a short `timeoutSeconds`, `diagnostics` while it runs |
| the two disagree | believe `manytalk test`; find what the image holds that the files lack |
