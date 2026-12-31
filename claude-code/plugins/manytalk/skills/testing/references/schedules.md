# Checkpoints, schedule scripts and seeds

How to make a test of concurrent code deterministic. Read it before writing a test whose outcome
depends on which process gets somewhere first. Such tests run under `manytalk test --project .`;
`run_tests` skips any test that installs a script (a script steers every process of the image it is
installed in, and the served image holds the server's own processes and every workspace).

## Why: an unscripted race varies

A reader future reads a shared cell while the test writes it. Which value the reader sees depends
on the scheduler: under the reference executor on the seed, under the parallel executor on the
moment.

```smalltalk run
| reader results |
reader := [ :aCell | [ | seen |
	Checkpoint reach: #reading.
	seen := aCell at: 1.
	Checkpoint reach: #read.
	seen ] future ].
results := (1 to: 20) collect: [ :i | | cell future |
	cell := SharedStorage size: 1 initial: 0.
	future := reader value: cell.
	cell at: 1 put: 42.
	future value ].
results allSatisfy: [ :each | each = 0 or: [ each = 42 ] ]
"=> true"
```

Assert only what holds in every order, as here: that a run contains both values is no fact either.
Under the reference executor every scheduling decision — the quantum while another process is
runnable, the wake order, the switch at an unscripted checkpoint — is drawn from the seed, so
`manytalk test --project . --seed 7 --filter CellOrderTest` replays one interleaving exactly, and
`--seeds 1..500` explores many. That finds a race; a script then pins each order down.

## Checkpoints

- `Checkpoint reach: #name` arrives at a named point. With no installed script naming it, it does
  nothing but give the reference executor a seeded chance to switch processes (under the parallel
  executor nothing at all), so application code may carry checkpoints that only tests constrain.
  With a script naming it, the arriving process records its arrival, then holds until every
  predecessor the script declares for the name has been arrived at. The hold is a managed wait: a
  cancellation point, like any other wait.
- `Checkpoint await: #name` parks until anyone has arrived at the name since the script was
  installed, and records nothing. It is how a test waits until another process got somewhere —
  one of the runtime's own points (`#childAccepted` when a spawned child is accepted,
  `#awaitOutcomeParked` when a process parks awaiting an outcome) or one of yours — before it acts.

## Scripts

```smalltalk
script := ScheduleScript named: #writeFirst.
script checkpoint: #written.                     "declare a name"
script checkpoint: #proceed for: 'worker'.       "only the process named 'worker' is held there"
script checkpoint: #step for: 'worker' occurrence: 3.   "only the role's third arrival"
script order: #written before: #proceed.         "a happens-before edge"
script sequence: #(#written #reading #read).     "declare the new names, ordered one after another"
script thread: 'worker' sequence: #(#a #b).      "one role's program order, declared with the role"
```

- **Roles.** A process takes a role by naming itself, `Processor activeProcess name: 'worker'`;
  a name bound to a role constrains that process alone, and every other process passes it freely.
  A plain role binding is consumed by the role's first arrival: a second process of the role
  arriving there fails the run (`already reached`). Every turn of an actor runs under the actor's
  name, and parallel collections' invocations have none: bind those by occurrence (`for: 'A'
  occurrence: 3`, or `for: nil occurrence: 2` counting every process).
- **Validation.** Installing checks the script before anything runs: unknown, duplicate and
  self-ordered names and cycles fail with `InvalidSchedule`. A name is declared once.
- **`runSchedule: aScript during: aBlock`** (a `TestCase` method) installs the script, evaluates
  the block, fails the test unless every declared name was arrived at, and uninstalls the script
  on every exit. In an image served by `manytalk mcp` or `manytalk serve` it skips the test
  instead, before installing anything.
- **One test method per order.** Each method claims one order and asserts its outcome; two orders
  are two methods.
- **Holds and releases.** To act while another process is held — cancel it, change what it will
  read — wait for its arrival with `Checkpoint await:`, act, then reach the name the script
  declared as its predecessor. Declared edges form an acyclic graph: the waiting side is `await:`,
  never a second edge, which would be a cycle.
- **Observe through values.** Processes report to the test through a `SharedStorage`
  (`SharedStorage size: 2 initial: nil`, then `log at: 1 put: #claimed`) or through a future's
  value, never through objects the test's process owns, which may not cross to another process.
- **The trace.** `RuntimeDiagnostics checkpointTrace` answers the names passed since the install,
  in order, the runtime's own points among them: a reading for debugging a script, not an
  assertion of your application's behaviour.

A cycle is refused before anything runs:

```smalltalk refused
| script |
script := ScheduleScript named: #cyclic.
script sequence: #(#a #b).
script order: #b before: #a.
TestCase new runSchedule: script during: [ nil ]
"=> InvalidSchedule: cyclic schedule among #a, #b"
```

A script whose points were not all reached fails the test, naming them:

```smalltalk refused
| script |
script := ScheduleScript named: #neverReached.
script checkpoint: #ready.
TestCase new runSchedule: script during: [ nil ]
"=> TestFailure: schedule #neverReached incomplete: #(#ready)"
```

Under `manytalk test`, a run in which every process is held — a script whose order cannot happen,
a wait nobody ends — is an error, `deadlock: …`, naming where the processes wait.

## A scripted test class

Both orders of the race above, one method each: the reader sees the write when the test writes
first, and misses it when it reads first, under every seed and under `--parallel` alike.

```tonel
"The reader of a shared cell against the test's write, in both orders (schedule scripts: run with
manytalk test --project)."
Class {
	#name : #CellOrderTest,
	#superclass : #TestCase,
	#category : 'Shapes-Tests'
}

{ #category : #support }
CellOrderTest >> readerOf: aCell [
	"A future that reads aCell between its checkpoints #reading and #read."
	^ [ | seen |
		Processor activeProcess name: 'reader'.
		Checkpoint reach: #reading.
		seen := aCell at: 1.
		Checkpoint reach: #read.
		seen ] future
]

{ #category : #tests }
CellOrderTest >> testReaderSeesAnEarlierWrite [
	| script |
	script := ScheduleScript named: #writeFirst.
	script sequence: #(#written #reading #read).
	self runSchedule: script during: [ | cell reader |
		cell := SharedStorage size: 1 initial: 0.
		reader := self readerOf: cell.
		cell at: 1 put: 42.
		Checkpoint reach: #written.
		self assert: 42 equals: reader value ]
]

{ #category : #tests }
CellOrderTest >> testReaderMissesALaterWrite [
	| script |
	script := ScheduleScript named: #readFirst.
	script sequence: #(#read #writing).
	self runSchedule: script during: [ | cell reader |
		cell := SharedStorage size: 1 initial: 0.
		reader := self readerOf: cell.
		Checkpoint reach: #writing.
		cell at: 1 put: 42.
		self assert: 0 equals: reader value ]
]
```

In the first method the reader holds at `#reading` until the test has written and reached
`#written`; in the second the test holds at `#writing` until the reader has read and reached
`#read`. A name a script does not declare (`#writing` in the first, `#reading` and `#written` in
the second) passes freely. The same order checked as a doit:

```smalltalk run
| reader script var seen |
reader := [ :aCell | [ | read |
	Checkpoint reach: #reading.
	read := aCell at: 1.
	Checkpoint reach: #read.
	read ] future ].
script := ScheduleScript named: #readFirst.
script sequence: #(#read #writing).
TestCase new runSchedule: script during: [ | cell future |
	cell := SharedStorage size: 1 initial: 0.
	future := reader value: cell.
	Checkpoint reach: #writing.
	cell at: 1 put: 42.
	seen := future value ].
seen
"=> 0"
```

## The parallel executor

`manytalk test --project . --parallel` runs the same tests on several workers over the shared
heap. Installed scripts are honoured there too, unscripted checkpoints proceed without a decision,
and a seed only labels a repetition: a reproduction is a loop over seeds (`--parallel --seeds
1..1000 --filter CellOrderTest`), not one seed. A test is limited to 10 s of wall clock there
unless `--timeout` says otherwise. Run a concurrent test under both executors before you trust it.
