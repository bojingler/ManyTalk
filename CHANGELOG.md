# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### TESSERA (branch)

- TESSERA's changes — the extension's and those under ManyTalk's hood — are recorded by milestone in
  [tessera/CHANGELOG.md](tessera/CHANGELOG.md); at the merge with `main` the hood's entries come
  here.

## [0.9.3] - 2026-12-25

ManyTalk 0.9.3, the 0.9 series' third patch release (the administrator's decision D217): main since
0.9.2, below. It fixes defects that go back to earlier releases, found by comparing the
specification with the code and in the reviews of the fixes. **One of them can change what a program
does:** a `^` in a nested block of a parallel task, a future or a fork ended that child as if it had
succeeded, and a transaction committed what was written before it; now it signals `CannotReturn`, as
the specification has it. The first entry under "Fixed" says what to write instead. Shared storage
that a borrower lends on returns to its lender alone, where it was open to everybody afterwards.
Accesses that wait for borrowed storage are woken when they can go on, keep their turn, and no
longer wait for each other in a circle. A very large transaction no longer makes others fail while
it commits, and a number with a huge exponent no longer blocks the process that reads it. A copy of
a range checks the range before it allocates.
**Images of 0.9.0 to 0.9.2 run as they are**: image format 2, bytecode 2 and runtime layout 12, as
there; the fixes of the library's own methods come with a rebuilt image (`manytalk build`, or
`build --project` for an application's). For macOS on Apple Silicon and Windows 11 on x86_64. Built with
rustc 1.100.1 (20ddd0171 2026-11-25) on both platforms; the archives
`manytalk-0.9.3-macos-arm64.tar.gz` and `manytalk-0.9.3-windows-x86_64.zip`, which replace 0.9.2's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents, each with its
SHA-256 beside it.

### Changed

- **0.9.2 accepted** (D216) and released; the roadmap moves to 0.10.0.

### Fixed

- **A `^` in a nested block of a child signals `CannotReturn`** (§5.4, §6.8.8, §11.5, §18.4; ADR-011's
  amendment on the home of a child's body). In
  `[ #(1 2) do: [ :x | x > 1 ifTrue: [ ^ x ] ]. 0 ] future value` the `^` ended the future as if it had
  answered 2. What followed it was skipped without a word, a `parallelDo:` ended normally, and a
  transaction committed what was written before it. So it was in every kind of child — futures, tasks,
  forks, parallel collections and reductions, inside a transaction too — wherever the `^` stood in a
  block that the child's block makes: the block of a `do:`, the receiver or the handler of an `on:do:`,
  the receiver or the cleanup of an `ensure:`, the block of an `atomic:`. The home of such a block is
  the method that wrote it, in another process, so the child now signals `CannotReturn`, as it did for
  a `^` in its own block: it handles the error or fails, and its transaction aborts. A cancelled child
  whose cleanup performs such a `^` and doesn't handle the error ends failed, no longer cancelled. In
  0.9.2 and before.
  - **What to write instead.** End the child's block with the value: `detect:ifNone:` for a search,
    `ifTrue:ifFalse:` for a choice. Or put the loop with its `^` into a method that the child calls:
    a `^` returns from the method around it, there as everywhere. A doit, an actor's turn and a block
    in the process of its method return as before.
  - `Context >> home` answers `nil` for the body of a child or of a safe callable's invocation and for
    the blocks made in it, where it answered the body's own context; `isBlockContext` answers true.
- **A borrow of shared storage that was lent on works, and its return opens the storage to nobody
  but its lender** (§4.15.2, §4.15.4–4.15.6, §4.16.1; ADR-018's amendment on sub-leases of a
  storage).
  A child that holds an exclusive borrow of a `SharedStorage` with `delegation: #partition` can lend
  the whole storage on to a child of its own. Until now the inner child got `AccessSuspended` for its
  own reads and writes. When it had returned the storage, everybody could read and write the cells,
  although the outer borrow was still live. Now the innermost holder reads and writes, everybody
  else waits or gets `AccessSuspended`, and each return gives the cells back to the next holder
  outside. The same holds inside a transaction: a closed child that has returned such a storage no
  longer lets others read what the transaction has not committed. A program that relied on the open
  storage now gets `AccessSuspended`; it can use `awaitAt:` and `awaitAt:put:`, which wait until every
  borrow that suspends the access has returned — for a stranger the outer one, too —, or wait for the
  outer child to end.
- **A transaction notices when storage it had lent on comes back** (§3.4.1, §16.3; the same
  amendment). The holder of an exclusive borrow of a `SharedStorage` could read other shared storage
  in a transaction, get the cells back from a read-only borrow it had issued, write them and commit,
  although what it had read was no longer current. The transaction now runs again, also when a closed
  child of it makes the access. 0.9.2's entry on storage that comes back names this case as not
  covered.
- **A number with a huge exponent is read at once** (`Json`; `asNumber`, `Number readFrom:` and the
  compiler in the image for a number with a decimal point; ADR-008). Each computed the power of ten
  first, which for the JSON text `1e2147483647` or for `'1.5e2147483647' asNumber` took practically
  for ever. In a server every client that is let in could send such a number, and the long
  calculation held up the other processes too, for seconds at a time under the parallel executor,
  and a cancellation as long. No power is computed now that the range of Float doesn't need: the
  answer is infinity, or 0.0 for a huge negative exponent. In 0.9.2 and before.
- **Numbers are read as the nearest Float over the whole range.** `Json` read numbers near the lower
  end of the range as 0.0, `2.2250738585072014e-308` for one, a very long number with a negative
  exponent as NaN, and others with an error in the last digits. `asNumber` and the compiler in the
  image read numbers of more than 300 digits near the upper end as infinity, and could miss the last
  bit below 2.2e-308. The calculation is exact now and rounded once.
- **A very large transaction no longer makes others fail while it commits** (ADR-019's amendment on a
  commit's stripes). A transaction that wrote more than about 250 000 slots of shared objects took
  seconds or longer to commit: for each write that shared its lock with an earlier one it searched
  the list of its locks, 9.5 billion steps for 400 000 slots of one Array and 92 billion for
  1 000 000. Others gave up waiting for the locks meanwhile, whatever shared object they used. An
  ordinary access got a wrong error (`SubscriptOutOfBounds`, or "Improper store into indexable
  object"). A transaction that committed at that moment got a fatal one that ended its process,
  without its handlers and cleanups; in the main process that ended the run. The commit no longer
  searches; the known limits say what remains. In 0.9.2 and before.
- **Two large shared objects in one transaction no longer get in each other's way** (ADR-019's
  amendment on the indexes of a large attempt). From some thousand written slots or cells each on,
  and depending on the objects' identity hashes, an access to the one could walk over all that the
  transaction had written to the other. The transaction got slow, and a single access could hold up
  a collection and with it every process. The commit did the same with everything locked: with two
  `SharedStorage`s of 15 000 cells each, others that used one of these cells meanwhile got
  `SubscriptOutOfBounds` for a valid index, or `BoundaryViolation` for a value that may be stored.
  In 0.9.2 and before.
- **A test of the process list passes with two and three workers**: it took a parallel executor with
  fewer than four workers for the reference executor, on which no member of a collection runs while
  the test asks. The test alone was wrong.
- **Output that nobody reads no longer holds up the other processes** under the parallel executor. A
  process that wrote to a full pipe held its worker, and the next collection waited for it, one core
  spinning, until somebody read. The worker now lends its roots during the call; so it does for the
  report of an unhandled exception. In 0.9.2 and before; nothing was lost.
- **A save warns of a method whose whole body is one block**, which nothing evaluates: what a source in
  a Tonel file's brackets, `selector [ … ]`, compiles to. The browser's save and class definition and
  MCP's `save_method` and `define_class` saved it without a word.
- **`define_class` on the base `"absent"` says that the class was removed**, where the image still
  holds a version of it; it said that the class exists, which `find_class` denied. `remove_class` on
  that base answers `notFound`.
- **A `#boundedSequence` field takes a read-only Array alone** (ADR-011 F). In an escape schema or
  an export projection it took any other value with fields for a sequence of them: `1 to: 5 by: 2`
  arrived as `#(1 5 2)`, `3 @ 4` as `#(3 4)`, without a mark. In a schema such a value now violates
  the declared kind (§19.11.6: descriptive delivery, the field omitted); in a projection it is
  described by the projection's own rule, as itself where it may cross. In 0.9.2 and before; to pass
  an Interval's elements, store `asArray asReadOnlyCopy`.
- **A `Warning` or `Notification` forwarded inside `atomicNested:` aborts the enclosing transaction**
  (§18.1; ADR-019 L.1). Forwarded with `pass`, `outer` or `signal` and accepted by no handler of the
  transaction, it left the nested block alone: the enclosing transaction ran its default action and
  committed without the nested block's part, and a handler outside was never asked. The member of a
  parallel collection that forwards one in a nested block of its own fails now, as without the
  nested block. An `Error` was not concerned, nor a subclass without an escape schema, which crosses
  as a `TransactionFailure`, nor a transaction without `atomicNested:`. In 0.9.2 and before.
- **A cancelled test run loses no running test.** A cancel that arrived after `TestRunner` had spawned
  a test's process and before it held the task ended the run without cancelling the test, which went
  on unnamed by the run (`stillRunning`). A cancel may be delivered at any scheduling safe point
  (§8.2); in a cleanup it waits (§8.4), so the runner spawns there. In 0.9.2 and before. A program
  that must not lose a task does the same (since 0.9.1), within the block whose cleanup cancels the
  task: `[ [] ensure: [ task := Task execute: [ … ] ]. … ] ensure: [ task ifNotNil: [ task cancel ] ]`.
- **A selected allocation domain and a dynamic binding no longer outlast a call whose block never
  runs** (§4.12.2). `region allocateDuring: nil`, or a number in the block's place, left the region
  selected until the process ended: later objects became its members, and its transfer unit refused
  every allocation. `DynamicBinding >> value:during:` left its value bound in the same way. A plain
  cancellation was enough too: accepted just after the selection, or the binding, it ran the cleanup
  blocks further out with the inner region still selected, or the inner value still bound. In 0.9.2
  and before.
- **`awaitAt:` and `awaitAt:put:` on a storage that was lent on no longer wait for each other**
  (§4.14.2; ADR-019's amendment on the waiting accesses' turn). A child that had lent its borrowed
  storage on and waited for it to come back could wait for ever: when another process had begun to
  wait for the same storage before it, the child stood behind that process, which itself waited for
  the child to end. In 0.9.2 too. Now an access waits for the borrows that suspend it, and behind an
  earlier access only when no borrow suspends that one any more. The order in which accesses began to
  wait still holds among those that could go on; one that a borrow still suspends can be passed.
- **A borrower no longer waits for an access that waits for the borrow** (§4.14.2, §4.16.6; the same
  amendment). When `awaitAt:put:` had waited for a storage that another transaction had lent to a
  closed child, and an ordinary borrow was accepted before it went on, it waited on for that borrow
  but kept holding back every lending of the storage inside a transaction. A borrower that lent the
  storage on inside a transaction then waited for the access, and the access for the borrower's end.
  The access now stops holding such lendings back when it waits for an ordinary borrow. In 0.9.2 too.
- **Nor for a transaction that waits for the borrow** (§4.14.2, §4.16.6; the same amendment). A
  transaction that had to start again because another one had lent storage to a closed child held back
  the lendings of that storage by younger transactions until it had committed. When its `awaitAt:` or
  `awaitAt:put:` then waited for an ordinary borrow, and the borrower lent the storage on inside a
  transaction of its own, the two waited for each other for ever. The transaction now stops holding
  them back while it waits for a borrow. In 0.9.2 too.
- **A lending in input order inside a transaction no longer waits for an access that waits for the
  transaction** (§4.16.4, §4.16.6; ADR-020's amendment on whom a regrant waits for). Two forms never
  ended, both in 0.9.2 too:
  - A member of a transaction had been lent a storage and lent it on to members of its own, one after
    the other (`assignment: #sequential`). Another process waited to write the storage. The second
    member waited for the write to be made first, and the write waited for the outer lending to end.
  - Two transactions each lent one object for a whole operation and one in input order, and two other
    processes each needed one object of both.

  Now the next member waits for another process's access only if no lending inside a transaction keeps
  that access waiting. An access that is passed by goes before the next lending of the storage or
  object, and before the next member as soon as nothing else keeps it waiting.
  What counts is what the access itself waits for, not what its process waited for before, in a wait
  that was cancelled.
- **An access that waits for a member of such a lending keeps its place when it is woken early**
  (§4.16.6; the same amendment, "When a registration ends"). With several workers a process that waited
  to write what a member had been lent could be woken while the member still held it, by a second
  request to cancel its task, for example. If the member ended in the very moment in which the process
  looked again, its place was lost: the next member went first, once, and did not see the write. The
  write itself was never lost. In 0.9.2 and before.
- **A lending in input order to many members no longer allocates where nothing may be allocated**
  (§27.6.8; ADR-018 B.7). Granting the lease to the next member could enlarge a table of the runtime.
  A debug build stops there with a panic, seen with five transactions of 40 members each; a release
  build enlarges the table and goes on, so that a program sees nothing of it. In 0.9.2 and before.
- **A copy of a range that a sequence does not have signals `SubscriptOutOfBounds`, however far the
  range reaches** (ANSI `copyFrom:to:`; `first:`, `last:`, `allButFirst:` and `allButLast:` are made
  with it). An Array, an OrderedCollection, a WeakArray and a ByteBuffer allocated the copy before
  they looked at an index: `{ 1. 2. 3 } copyFrom: 1 to: SmallInteger maxVal` and `first: SmallInteger
  maxVal` ended the process, where no handler of it can help, and a start as far below 1 signalled a
  plain `Error`. A nearer index was refused as it should be, but only after its copy had been
  allocated and charged to a lease's quota. The bounds are checked first now. A range without an
  index (`stop < start`) still answers an empty copy. In 0.9.2 and before.

### Known limits

Found while 0.9.2 was being tested, in 0.9.1 as well:
- **A process that ends without claiming a transfer result does not cancel its producer** (§4.20.2,
  §4.20.4), which runs to its end. Send the receiver `abandon` before the process ends.
- **A failure of a parallel collection inside another one is reported without its cause** (§19.11.9):
  `causes` is empty and `isTruncated` answers `false`.

Found since, in 0.9.2 as well:
- **While a transaction that writes ten million slots of shared objects or more commits, another one
  that commits at that moment can fail** (ADR-019 D.6). It waits for the locks a fixed number of looks
  and then gets a fatal error that ends its process, without its handlers and cleanups; in the main
  process that ends the run. In our runs nobody failed beside 8 million slots; beside 16 million, on
  a busy machine, the main process did, and a slower or busier machine can get there earlier. An
  ordinary access waits as long at most and would get a wrong error then (`SubscriptOutOfBounds`, or
  "Improper store into indexable object"); no run showed that. Write in several transactions, or let
  nobody else use shared objects meanwhile.
- **An Integer written with an exponent of many millions keeps the process that reads it busy
  practically without end**: `1e2147483647` in source text, in `Compiler evaluate:`, `asNumber` or
  `Number readFrom:`. Its value is exact, so all its digits are computed, and another process can
  wait with it for seconds at a time. Check a text from outside before you make it a number.
- **An `Outcome` or a `FailureDescription` carries an owned object to another process** (§7.5;
  ADR-011 D.2), where an Array with the same object is refused with `BoundaryViolation`. The other
  process learns the object's class and size; every access to its contents signals `OwnershipError`.
- **A cancellation is lost where a `ScheduleScript` holds the acceptor of a transactional
  collection** at `#childEstablished` when it is requested: the process ends as succeeded. Without a
  script there is no such hold.
- **An exception without an escape schema loses its class's name where it leaves an `atomicNested:`
  block and the transaction around it** (§18.2, ADR-019 L.1): `tag` of the `TransactionFailure` is
  `#TransactionFailure` instead of the name, and a `Notification` counts as an error, so that with no
  handler outside the process ends where `atomic:` alone answers nil. Declare an escape schema.
- **`temporaryDisjointRangesOf:specifications:` takes any object with two fields for a pair of start
  and length** (§4.23.3): `2 to: 4` describes four slots from the second, not the second to the
  fourth. Give Arrays of two integers.
- **A refused `shallowCopy` stays charged to an allocation lease's quota** (§27.6.3, ADR-018 C.6):
  the copy of an object that may not enter the region, one that holds a block say, signals
  `BoundaryViolation` as it should, and enough of them exhaust the quota.
- **A failure in a cancelled task's cleanup can be recorded as a cancellation** (§8.5). An error the
  cleanup leaves unhandled runs the inner `ensure:` blocks on its way out; where one of them signals
  an exception that a handler still inside the cleanup ends with `return:`, the outcome is cancelled
  instead of failed. The error is reported all the same. Handle the error itself in the cleanup.
- **A call that holds up a worker can hold up other processes with it** (§27.2). A worker looks into
  another worker's queue only when it has nothing else to run. If one worker is held up, by output to
  the Transcript into a pipe that nobody reads, for example, and every other worker has a process that
  never waits, such as a loop with `Processor yield`, the processes in the queue of the first one wait
  until its call returns. While a worker is free, it takes them over. Network calls don't hold up a
  worker.
- **With `--low-latency`, a quota does not count what a child allocates in its default lease**
  (§27.6.3; ADR-018 C.6): under a lease made with `withQuota:`, a structured child that allocates
  without a lease of its own is not refused when the quota is spent. What the lease's holder allocates
  itself is counted, and without the option, the default, so is the child's.
- **With `--level0`, what follows a message that signals can take the program with it** (§2.6), since
  the process goes on while that message is still pending. Under a handler for `SubscriptOutOfBounds`,
  `'abc' copyFrom: 5 to: 9. Array new: SmallInteger maxVal` ends the process with "allocation failed",
  with either form of the option, and `'abc' copyFrom: 5 to: 9. [ true ] whileTrue` loops with `--level0`
  alone until somebody cancels its task. Without the option, the default, both reach the handler.
- **The full performance baseline was not measured again** (D207, D217): 0.8.0's stands, and the
  next one comes with 0.10.0. The release gate runs the three scaling checks again; in 0.9.2's they
  read 10.58 times for G.5, 9.16 for Q.2 and 3.90 for D38's row.
- 0.9.2's other limits still hold, but for the return of a read-only borrow to a transaction, which
  is fixed: a transaction that handles `AccessSuspended` and then repeats the access commits having
  seen both states; a value that another process completes while a transaction holds a reference to
  it is read as completed; a `^` out of an `ensure:` block commits a transaction that an error was
  aborting; an owner can allocate into a region it has lent as a whole; an error whose payload
  shares its parts more than 12 levels deep arrives as `TransactionFailure`; returning an allocation
  lease inside a nested `select:during:` signals `OwnershipError` at the end of the inner block; and
  0.9.1's.

## [0.9.2] - 2026-12-24

ManyTalk 0.9.2, the 0.9 series' second patch release (the administrator's decision D215): main since
0.9.1, below. It fixes defects that a comparison of the specification with the code found, and those
the reviews of the fixes found beside them; its one addition is `AllocationDomain reporting:`, for a
handler that reports a failure. A region that is sealed or was handed over takes no further
allocation, and the refusal reaches the program, where 0.9.1 went on without end. A transaction does
not commit what it read together with storage that came back to it later. Comparing values whose
parts are shared or nest deeply neither stalls nor ends the program. An object that only looks like
a region is refused. **Images of 0.9.0 and 0.9.1 run as they are**: image format 2, bytecode 2 and
runtime layout 12, as there; the fixes of the library's own methods come with a rebuilt image
(`manytalk build`, or `build --project` for an application's). For macOS on Apple Silicon and
Windows 11 on x86_64. Built with rustc 1.100.1 (20ddd0171 2026-11-25) on both platforms; the
archives `manytalk-0.9.2-macos-arm64.tar.gz` and `manytalk-0.9.2-windows-x86_64.zip`, which replace
0.9.1's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents,
each with its SHA-256 beside it.

### Changed

- **0.9.1 accepted** (D214) and released; the roadmap moves to 0.10.0.

### Fixed

- **A transaction no longer combines what it read with storage that came back to it later**
  (§3.4.1, §16.3, §16.4; ADR-019's amendment of slice WS-RA). A transaction that had read shared
  storage and then used storage that another execution gave back while it ran could see, and commit,
  a combination of states that never existed: an old counter beside the new contents of a buffer
  that a child had filled and returned. Three events that give storage back so are treated now: the
  return of a borrow, the return of an allocation lease (a structured child's default one included),
  and an actor's acceptance of a message with a transfer unit. The transaction moves its view past
  the event before it uses the storage, and runs again from its start where something it read has
  changed since. This holds for reads, writes, copies and other bulk operations, for closed
  children, and for the description of a failure. Three cases are known and not covered yet: a
  transaction that handles `AccessSuspended` and then repeats the access in the same attempt; the
  return of a read-only borrow of a `SharedStorage` to a transaction that itself holds the storage
  under an exclusive borrow; and a value that another execution completes while the transaction
  holds a reference to it.
- **A closed child's failure no longer keeps its transaction running for ever** (§16.5, §19.2,
  §20.13; ADR-019's amendment of slice WS-RA). Where a closed child failed, or described a failure
  with `FailureDescription of:`, and the description read a shared object that had changed together
  with something its parent had read before, the child ran again without end instead of the whole
  transaction. 0.9.1 has this defect as well. The transaction now runs again from its start.
- **A stale range specification runs the transaction again** (§4.23.4, §16.5; ADR-019's amendment of
  slice WS-RA). Where `temporaryDisjointRangesOf:specifications:` or `temporarySlotsOf:indices:` in
  a closed child read specifications that another transaction had changed, the child got an
  `OwnershipError` or `InvalidFootprint`, which it could handle, and the transaction could commit.
  Outside a transaction, specifications that another transaction has lent are waited for (§4.16.6),
  and ones under a live borrow signal `AccessSuspended` (§4.15.6).
- **Allocation under a selected region that is sealed or was handed over is refused** (§4.12.2,
  §4.17.1; ADR-018's amendment of slice WS-RG). A block of `allocateDuring:` that seals its region
  with `TransferUnit define:` and goes on allocating never ended in 0.9.1 at an instantiation —
  `Array new:`, a brace array, a concatenation —, while a copy was allocated in the sealed region;
  after the unit was sent, everything the block allocated, and what the structured children it
  started allocated, went into the new owner's region. Each such allocation now signals
  `RegionSealed` while the region is sealed, and `OwnershipError` once it is no longer the
  process's, before anything is allocated; the selection stays in force, and an allocation succeeds
  again after the owner's `unseal`. Structured children are refused before one starts. Values
  (numbers, an `Association`, a completed String), blocks and futures are made as ever, and an
  exception goes to the process's own region then, so the refusal can be handled inside the block;
  while the region accepts allocations nothing changes. The argument Array of `send:with:` and the
  builder of a concatenation are ordinary allocations and are refused: `send:withArguments:` takes
  an Array made before.
- **A nested `allocateDuring:` gives the outer region back whatever became of it** (§4.12.2; the
  same slice). When the inner block sealed the outer region or handed it over, the end of the inner
  block signalled an error in 0.9.1, and the outer region was no longer selected. It is selected
  again now, and refuses as above.
- **Primitives take only the runtime's own regions, units, footprints, receivers, actor controls,
  messages and processes** (§4.17.1, §4.11.2, §28.2; ADR-018's amendment of slice WS-RG). Some
  asked only for the class of such an object, which `basicNew` and `instVarAt:put:` can imitate.
  `TransferUnit define:` given an imitated `OwnedRegion` sealed the process's own home region, and
  sending the unit ended the virtual machine with a stack overflow; other imitations ended it with
  a fatal error, bound a receiver to a request, or read the slots of a real control; `name` of an
  imitated `Process`, asked in another process, answered an object its maker had kept in it. Each is
  refused now with an error. An `AllocationRequest` whose `into:` is no region ended the virtual
  machine as well, with nothing imitated: an Integer there, and a `RegionControl`, which was
  accepted by accident, are `InvalidArgument`; an `OwnedRegion` and a `RegionDescriptor` are taken
  as before.
- **A failure inside a region that refuses allocation is reported as itself** (§4.12.2; the same
  slice). A handler runs before `allocateDuring:` is left, so the test runner's and the tools'
  handlers were refused their own allocations: a failing test was recorded as the refusal, or the
  refusal left the run, and an evaluation answered it in place of its failure. `TestResult`,
  `TestRunner`, the assertions' texts, the evaluation's answer, the inspector's print string and the
  refusal of a class definition whose `initialize` failed are built in the default domain where the
  selected region refuses allocations, and in that region as before where it admits them. A handler
  of your own does the same with the new `AllocationDomain reporting: [ … ]`, which asks the new
  `AllocationDomain admitsAllocation` first; the comment of `AllocationDomain` says so, and that the
  set of `on: RegionSealed, OwnershipError do:` is made before the block.
- **Comparing values whose parts are shared or nest deeply** (§1.1, §1.7.3, §1.7.4; ADR-001's
  amendment of slice WS-EQ). `=`, `==`, `~=` and `~~` visited a part of a value once for each path
  to it, so that two separately built values of 40 levels, each an association of the one below with
  itself, were not compared within 20 s; and they recursed on the native stack, so that two values
  nested 100 000 deep ended the whole program with a stack overflow, on a worker thread already at
  10 000 (`==`) and 20 000 (`=`) levels, no handler reached. So did what compares by `=`: `Set`,
  `Dictionary`, `indexOf:`, `=` of Arrays. In every release so far. A comparison now looks at some
  1024 pairs of parts at most before it changes to a form that looks at no more pairs than the two
  values have parts, however many paths reach them; its working storage is bounded by the size of
  the two values as they are stored, and the native stack does not grow with the nesting. The
  answers are the same. Flat and small values are compared as before, without working storage; where
  that of a large comparison cannot be had, the comparison ends as a refused allocation does, with
  the existing out-of-memory, for a child's observer `ResourceExhausted`.
- **A test of a cancelled test run in the browser no longer fails on a machine under heavy load**:
  once the session had given the run up, the test asked it again and again whether it was free, and
  read every earlier answer for each question, until its step budget ended. The test alone was wrong.
- **The low-space tests follow the kernel image's size**: under their fixed bound of 24M the program
  they watch no longer fitted, and which process then ran out of memory was a matter of order.

### Known limits

- **Transactions and storage lent to others: three cases are open** (§3.4.1, §16.3; ADR-019's
  amendment of slice WS-RA). A transaction that handles `AccessSuspended` and then makes the same
  access again, after the borrow returned, commits having seen both. A `SharedStorage` borrowed
  exclusively and lent on read-only can take a transaction's write that its reader did not allow
  for. A value that another process completes while a transaction already holds a reference to it is
  read as completed, whatever the transaction read before.
- **A `^` out of an `ensure:` block commits a transaction that an error was aborting** (§18.2,
  §18.4). End the block without `^`, or test for the error inside the transaction.
- **An owner can still allocate into a region it has lent as a whole** (§4.15.4).
- **An error whose payload shares its parts more than 12 levels deep leaves a transaction as
  `TransactionFailure`**, not as its own type: the export copies a shared part once for each path
  and stops at 4096.
- **Returning an allocation lease inside a nested `select:during:`** signals `OwnershipError` at the
  end of the inner block, and the inner region stays selected until the outer block ends.
- **The full performance baseline was not measured again** (D207, D215): 0.8.0's stands, and the
  next one comes with 0.10.0. The release gate runs the three scaling checks again; in 0.9.1's they
  read 10.66 times for G.5, 8.95 for Q.2 and 3.92 for D38's row.
- 0.9.1's limits still hold, as they were: a cleanup that never ends cannot be cancelled; a cancel
  at the very end of a run can be answered as such while the journal says `succeeded`; the browser
  can report a gap in the stream of changes that lost nothing; what `ensure:` costs was not timed;
  the search for stale references is no proof; and 0.9.0's.

## [0.9.1] - 2026-12-23

ManyTalk 0.9.1 fixed what 0.9.0 left (the administrator's decision D213): cleanups run whole, a
cancelled process stays cancelled, limits answer beside a cleanup that never ends, and six references
that a collection could leave stale are held. Images of 0.9.0 run as they are: image format 2,
bytecode 2 and runtime layout 12. For macOS on Apple Silicon and Windows 11 on x86_64; built with
rustc 1.100.1; the archives replaced 0.9.0's (D45).

### Fixed

- **`ensure:` runs its cleanup whole when a cancellation waits** (D209; ADR-003; WS-EN), however its
  receiver ended; a wait in a cleanup is no cancellation point.
- **A handler outside a cancellation's cleanup no longer ends the cancellation** (D212; ADR-003;
  WS-CX): it runs, and the cancellation goes on after it, inside a transaction too; a `ScopeFailure`
  tells of the cancellation (`cancellation`).
- **A cleanup that never ends keeps no caller waiting** (ADR-035 E.4; WS-LIM): `evaluate`, `inspect`,
  `run_tests` and a browser tab answer 5 s after a cancel at the latest, a cancelled test after 2 s,
  and name the process in `stillRunning`; the workspace answers `evaluatorBusy` until it ends.
- **Six stale references across a collection** (ADR-018 E.6, ADR-037 C.4): a task scope's exit, a
  turn's outcome under `--low-latency`, a minimal failure's `cause`, `run --eval`'s result, a super
  send onto a primitive that parks, and a projected stream.
- **A wake for nothing** ends neither a `ScheduleScript`'s hold nor a candidate's wait for its turn
  (ADR-011, ADR-020 J.3; WS-WK), and `manytalk test` no longer reports its own flush as a leftover.
- About thirty tests that looked twice, a heap test's fixed limit, and the browser check's `--edit`
  leg.

### Known limits

What 0.9.2's entry carries over, as it was:
- **A cleanup that never ends cannot be cancelled** (§8.3). Its process goes on until the image stops,
  and its workspace or tab refuses evaluations until it ends; one more than 5 s slow is answered in
  the same way.
- **A cancel at the very end of an evaluation or a test run** can be answered `evaluationCancelled` or
  `timeout` while the change journal says `succeeded`; the journal is right.
- **The browser can say that the stream of changes had a gap just after a class was defined** or
  versioned, in place of the class's own status (ADR-035). Nothing is lost.
- **What `ensure:` costs now was not timed** (D211); it is read with the next full baseline.
- **The search for stale references is no proof**: the Rust tests were not all run under that stress.
- 0.9.0's limits below that still hold.

The release's full entry is in its tag: `git show v0.9.1:CHANGELOG.md`.

## [0.9.0] - 2026-12-23

ManyTalk 0.9.0 opened the 0.9 series (the administrator's decisions D198 and D204). Its theme is
size: loading a class, making a Symbol and finding a method no longer cost more because the image is
large. **Images of 0.8 have to be rebuilt**: the image format is 2 (D201). For macOS on Apple
Silicon and Windows 11 on x86_64, with image format 2, bytecode 2 and runtime layout 12; built with
rustc 1.100.1; the archives replaced 0.8.2's (D45).

### Added

- **Low space, the almost-out-of-memory signal** (ADR-032 E.11; D200; WS-LS0 to WS-LS2, WS-LS4): low
  when a collection leaves three quarters of the heap's bound live, critical when five in a row
  leave under 2 % free. A line on standard error, `RuntimeDiagnostics lowSpace`,
  `awaitLowSpaceAfter:` and `watchLowSpace`, a notice to every MCP client and a banner in every
  browser tab; never an error.
- **`--method-cache-sets N`** (ADR-039 I; WS-M2) fixes the sets of every worker's method cache.

### Changed

- **The symbol table and the method dictionaries are hashed** (image format 2; ADR-038, ADR-039;
  WS-S1, WS-M1): a new Symbol moves no other entry, a method cache's miss reads 4.5 slots in the
  reference suite for 43 selectors, and a method's installation costs the same in a class of any
  size. The loader checks both and refuses what a lookup could not trust.
- **The method cache follows the image's size** (WS-M2), 1 024 to 16 384 sets, and is emptied by an
  increment.
- **The symbol table's weak pass runs on the collection's threads** (WS-S3, WS-S3b, WS-S3c), and its
  array no longer counts as words to copy: at 30 000 classes 7 to 11 % of a stop for 27 to 31 %.
- **At 30 000 classes** (WS-M3, `RESULTS.md`), against the tree before: a class loads in 0.25 of the
  time, programs over 4 000 and 16 000 classes take 0.73 to 0.86, a collection's pause is 8 %
  shorter.
- **Trusted slot reads in one locate** (WS-PF6): the reference suite in 0.89 of its time.
- **Resized objects carry their logical size** (D205; WS-PF6), where a world table behind a lock
  kept every one alive; the size survives an image save. `basicResize:` refuses a region-0 object
  and a block closure.
- **The stopped workers sleep through a long stop** (WS-PF7): the system time of the verifying form
  at 15 workers down to 0.13 of its amount on macOS and 0.08 on Windows, the walls level.
- **The §34.4 scaling checks count with the JIT on** (D206), D38's row held to 2.5 times (D208).
- The job slot's compiler defect was reported upstream
  ([llvm/llvm-project#253694](https://github.com/llvm/llvm-project/issues/253694)).

### Fixed

- **A Set or Dictionary filled from another no longer costs the square of its size** (F25; WS-K100):
  a table of more than 64 slots is walked in seven lanes, which changes its enumeration order.
- **Tight heaps lose less of their room to chunk tails** (WS-LS0).
- **A process could wait for ever on a wait that was over** (ADR-011; WS-MW), very rarely, in every
  release since the parallel executor came; no release was seen to hang.
- `scripts/check.sh`'s interrupt tests on Windows (D202), a heap test that hung on a loaded machine,
  and seven tests that could fail by chance.

### Known limits

What 0.9.1's entry carries over, as it was:
- **Images of 0.8 and older are not read** (D201): rebuild them with `manytalk build`. Before 1.0 no
  older image format is read.
- **Short pieces of work inside one transaction scale less than we want** (D208): bodies of about 10
  µs reach about 3.7 times one worker's speed on 15 workers of the release machine, held to 2.5; 5
  times is an open target. On Windows the row varies from about 3.3 to 4.2, a faster and a slower
  mode whose cause is not known (WS-PF7).
- **The scaling checks count with the JIT on** (D206), so they do not compare with the 0.8 series'.
- **Two interpreter loops read 1 to 2 % slower** than before the format change (`ifNotNil:` in a
  loop, large Arrays allocated in a loop), and `do:` over a Set 1.1 to 1.6 % without the JIT.
- **A collection's median pause in today's small image** is about 5 % longer (+0.018 ms), the p99 of
  a run level.
- **Large hashed collections enumerate in another order** (more than 64 slots; §11.2 leaves it
  open): a block that removes *other* elements from the collection it is walking misses some that
  stay and meets others twice. Enumerate a copy, or collect first and remove after.
- **Low space is a signal, never an error** (D200).
- 0.8.2's limits below that still hold, `check.sh`'s interrupt tests, low space, Symbol interning
  and the method cache lifted.

0.9.1 lifted the other: a cancellation that skipped or cut off the cleanup of `ensure:` (D209).

The release's full entry is in its tag: `git show v0.9.0:CHANGELOG.md`.

## [0.8.2] - 2026-12-18

ManyTalk 0.8.2, the 0.8 series' second patch release (the administrator's decision D198): a
process-local young space behind `--low-latency`, off by default (ADR-037), an idle trigger for the
collector, an MCP endpoint that waits without polling, and builds and loads at application size. For
macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout
10; built with rustc 1.100.1; the archives replaced 0.8.1's (D45).

### Added

- **The process-local young space, `--low-latency`** (ADR-037; D193, D195 to D197; slices WS-Y0 to
  WS-Y7): each process allocates its short-lived objects in a space of its own (`--gc-local-budget`,
  1 MiB) and collects it without stopping the others, under every executor, interpreted and
  compiled. On a heavy 1 GB MCP session no global stop over 50 ms falls inside a request. Without
  the switch the interpreter, the JIT and the suite run within 1 % of their time before it (D196).
- **The idle trigger** (ADR-032 E.10; D189; WS-K92): `serve` and `mcp` collect once when an image
  has been quiet, a collection is worthwhile and its predicted pause fits (`--gc-idle`).
- **`manytalk test --jobs N`** (WS-K86): the suite in N sessions side by side, merged as one job's.
- **The System view's pressure counters** (WS-E11): collections by trigger and by pause, the idle
  trigger, the transactions and the JIT, through `RuntimeDiagnostics` and on the page.
- The suite under varied salts (`tools/size_sweep.py --rerun`; WS-K83), and the architecture's parts
  held to the modules they describe (`tools/architecture_check.py`; D194).

### Changed

- **A process's out of memory is `ResourceExhausted` where the process was created** (D199; WS-K96);
  the main process's still ends the program.
- **Identity is the VM's** (D190; WS-K93): `==` and `~~` are answered before any lookup, no class
  but `Object` may define them, and nil, true and false are one instance each. **The `ifNil:` family
  is inlined** by both compilers (WS-K90): the suite allocates 32 % fewer words.
- **The MCP endpoint and its workspaces wait for events** (D189; WS-K89) in place of polling: a
  quiet endpoint wakes 1.2 to 2 times a second instead of 37 to 90, and the median latency falls by
  47 to 80 %.
- **At application size** (D179): the JIT's code region starts at 64 MiB and grows up to
  `--jit-code-limit`, 1 GiB (D185; WS-K80); loading classes at run time stays linear (WS-K81); Level
  0's predictor tables follow the image's size (WS-K82); a safe callable over immutable bindings
  shares one environment (WS-K91).
- **The builds and the check** (D187; WS-K84, WS-K85, WS-K87): the development build at optimisation
  level 1, the release build with thin LTO, cheaper verifiers, and `scripts/check.sh` side by side,
  about 5 minutes where it took 31. `docs/architecture.md` is an index of ten parts.

### Fixed

- **`build --project` of an application of 4 000 classes and more** (WS-K94), which ran out of its
  step budget; 30 000 classes and 300 000 methods build in 10.4 s.
- **A process's fatal VM error is reported** (WS-K96), where it settled without a word.
- **A collection's helper calling through half a published reference** (ADR-032 A.3; WS-K99), an
  LLVM miscompile seen in the heap verifier's build alone; the slot holds two words of its own now.
- **A panic of a world stop's leader ends the process** instead of hanging it (WS-K88), and
  `scripts/check.sh` runs on Windows with its temporary files on another drive and stops what it
  started on a signal.
- The Processes view's Cancel… in a narrow window; the benches under Cargo 1.100; `manytalk test`'s
  knock-ons beside a queued turn (WS-K79); several tests that failed by load or by a lucky hash.

### Known limits

What 0.9.0's entry carries over, as it was:
- **The young space is an experiment**: refused beside Level 0, either form; with the switch on, a
  store costs 2 to 5 % more under the JIT, an object 2 to 4 %, an actor's turn 7 to 8 %, the suite's
  wall 3 % (reference) to 7 % (parallel, the JIT on); Float and LargeInteger boxes stay global, a
  compaction evacuates the local spaces on the leader alone, and a worker's local pages are not
  given back on Windows.
- A one-way actor turn that fills the heap through its own frames reports its line, but its reporter
  gets no `ResourceExhausted`.
- The idle trigger has no effect on an image that polls: a browser tab's session, an MCP HTTP
  exchange in flight, `SharedQueue`'s `next` and `nextPut:`.
- A grown JIT region keeps its pages after a flush; Level 0's tables are sized when the session
  opens; `test --jobs N --parallel` gives each session the default workers.
- The selector index is not kept from change notifications (F16), and a doit's boundary warnings
  walk every class and method (F24).

0.9.0 lifted the others: the interrupt tests of `check.sh` on Windows, the missing low-space signal,
Symbol interning, the method cache and a method's installation in a large class.

The release's full entry is in its tag: `git show v0.8.2:CHANGELOG.md`.

## [0.8.1] - 2026-12-09

ManyTalk 0.8.1, a patch release of the 0.8 series (the administrator's decision D181): the JIT's
quantum as long in time as the interpreter's, the first library slices of round L, copies of shared
objects taken in one moment, and the size audit's first fixes. The JIT, Level 0's two forms and the
collector as in 0.8.0. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10; built with rustc 1.99.1; the archives replaced 0.8.0's (D45).

### Added

- **The everyday protocol of round L** (D168, D174; WS-L0 to WS-L1c; [the library
  audit](docs/library-audit.md)): objects, reflection, exceptions, numbers and printing, `assert:`,
  then collections, strings and streams; `Random`, `Point`, `Bag`, `SortedCollection` and `Stack`;
  text write streams over strings answer a `StringBuilder`.
- **`ScaledDecimal` and its literal** `1.50s2` (D175, D176; WS-L1a2): an exact fraction whose scale
  governs printing alone.
- [The size-sensitivity audit](docs/size-sensitivity-audit.md) (WS-K70), and the JIT-on column of
  the §34.4 checks on main (WS-P15).

### Changed

- **The specification admits scaled decimals to the baseline numeric domain** (§1.8.4, a compatible
  revision; D175).
- **The parallel executor's quantum is 8 times the steps under the JIT** (WS-J6, WS-J6b), about the
  same in time for compiled code: G.5 at 15 workers 10.06× instead of 7.39×; a doomed member of a
  transaction still notices within 1 024 steps.
- **`copy` and `deepCopy` read a shared object's state in one moment**, and `deepCopy` copies what
  the caller may read into the region its result goes to (D178, D180; WS-K72, WS-K75).
- **`ZeroDivide` is resumable**; `Exception >> description` answers the signaller's text;
  `Dictionary >> collect:` answers a dictionary with the same keys (D174 (5)); `RuntimeDiagnostics
  seed` answers a LargeInteger for a seed of 2^62 or more; `,` on Strings costs a constant number of
  steps.
- **Global lookups and the tools' walks stay linear at size** (WS-K76): `allClasses` takes 1 ms
  instead of 2.4 s at 30 000 classes. `docs/architecture.md` restructured for reading.

### Fixed

- **A transaction's read set and undo log hold each location once** (ADR-019; WS-K71, WS-K74): two
  colliding locations, re-read in turn, exhausted a parallel child.
- **Level 0's predictor gives every candidate method a record** (WS-K69), whatever the number of
  classes.
- **`manytalk test` keeps what one test leaves running from the next** and sizes its limits to the
  image (WS-K77); a class file of 20 000 methods is read in one pass (WS-K78).
- An invalid family member re-executes only after its owner has passed `#childInvalidated`
  (F-34.3-058, found by the release gate).
- `Float >> integerPart`, `//` and `rem:` by a float zero, `Dictionary >> addAll:`, `String >>
  asNumber` and write streams over new Strings failed or answered the wrong kind of value.

### Known limits

What later entries carry over, as it was:
- **A parallel callback costs more with the JIT** (ADR-036 E.6; D172): about 0.1 µs more an
  invocation, 1.2 to 1.3 times the JIT off's.
- **The JIT's longer quantum**: code that runs interpreted, is bound by calls into the runtime or
  runs compiled inside an attempt gets a quantum up to 8 times longer in time, about 58 to 75 µs.
- **A deep copy into a shared region**: `aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ]`
  raises `BoundaryViolation`.
- **A copy that reads a shared object behaves as a transaction**: it may retry without bound, an
  exception that escapes it arrives reconstructed and not resumable, a `postCopy` may run more than
  once, and a `deepCopyInto:` runs where I/O, actor requests and futures are refused.
- **Rebinding a global the runtime looks up by name stops the VM**: `Smalltalk at:
  #TransactionEffectError put: 3` ends the next use with a fatal error.
- 0.8.0's: what the JIT leaves to the interpreter, the rows it reads slower, what its gates leave,
  and the method cache.

The release's full entry is in its tag: `git show v0.8.1:CHANGELOG.md`.

## [0.8.0] - 2026-12-07

ManyTalk 0.8, the JIT's release (ADR-036; the administrator's decisions D163, D164 and D167): a
baseline JIT compiles each method and block at its first activation into arm64 code on macOS and
x86-64 code on Windows, onto the interpreter's own frames, with the interpreter's answers,
exceptions and step counts. It is on by default under the parallel executor (`--parallel`,
`--workers N`; D164 (2)), `--jit off` the opt-out; the reference executor, every session command's
default, never compiles. The interpreter itself takes about 0.70 of its time on `Plain`'s loop, and
0.7.0's known problems of the MCP commands are fixed. The language, Level 0's two forms and the
collector as in 0.7. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10; built with rustc 1.99.1; the archives replaced 0.7.0's (D45).

### Added

- **The JIT** (ADR-036; slices WS-J1a to WS-J3b3; the crate `mt-jit`): `--jit on|off` and
  `MANYTALK_JIT` for `run`, `test`, `serve`, `mcp` and `verify --fixpoint`. Templates over the
  interpreter's frame records compile slot access with ADR-002's check inline, the special
  selectors' SmallInteger and identity cases, jumps and closures; sends go through a per-worker
  inline cache, returns go on in the caller's code, and code inside a transaction's attempt is
  compiled for the attempt. `thisContext`, non-local returns and global stores stay the
  interpreter's. One code region per process (`MANYTALK_JIT_CODE_BUDGET`, 64M), W^X on macOS, a
  dual-mapped section on Windows. On one worker `Plain` takes about 0.29 of its interpreted time,
  `send` 0.08, the compiler about 0.50 (`RESULTS.md`, the J sections).
- **The JIT's correctness as gates of `scripts/check.sh`** (ADR-036 B.8, B.11), paired outcome by
  outcome with the reference executor (`tools/level0_diff.py`), and **the release gate run as the
  release ships**, the JIT on by default (ADR-036 F; WS-J5a).
- `THIRD-PARTY-NOTICES.txt` in the repository beside `LICENSE` (D161).

### Changed

- **The JIT is on by default under the parallel executor** (D164 (2)): about 64 MiB of address
  space for its code region a parallel session (commit charge on Windows); a Level 0 session and
  `--jit off` make none.
- **A cheaper interpreter step** (D164 (7); WS-T0): `Plain` at 0.70 of its time on the release
  machine, 0.83 on Windows; no row slower.
- **The ownership test inside an attempt made cheap** (WS-J3a): an attempt's own cost over the same
  loop falls from 45 % to 1.6 % on `Plain`; **`String >> at:` in constant time a character** over
  non-ASCII Strings (WS-K54).
- **The §34.4 checks' bodies are sized by their duration** (D171), and **the checks bind with the
  JIT off** (D172), the JIT-on readings recorded beside them; D38's check is 2.5× for the 0.8
  series. 0.8.0's §34.4 baseline in `RESULTS.md` (WS-P14).
- The Claude Code guide says that the plugin's server runs the reference executor and how to get
  more workers (D170); `docs/web-tools.md` in two parts with screenshots (WS-K57).

### Removed

- Support for 0.7.x (D45).

### Fixed

- **0.7.0's MCP problems** (D160; WS-MC5): a method whose source begins with a comment is written
  to a Tonel file the next start reads (wrong since 0.1.0), and the writer refuses text that would
  not read back; the browser tab outlives a rewind; checkpoints close their own unit.
- `manytalk test` honours `isAbstract` and `testSelectors` (WS-K64); a `manytalk mcp` whose input
  ended no longer waits forever for a hung image (WS-K63); on macOS a read of a socket shut both
  ways answers the buffered bytes (WS-K55); several tests made independent of their neighbours.

### Security

- **A killed or crashed server's token files are removed at the next start** (WS-K53), and
  `manytalk mcp header` refuses a dead server's token.

### Known limits

The limits 0.8.1's entry carries over, as they were: what the JIT leaves to the interpreter (the
reference executor and Level 0 never compile; only macOS on arm64 and Windows on x86-64 compile),
the rows the JIT reads slower (an attempt's entry, callbacks entered anew), what the JIT's gates
leave, and the method cache's costs. The rest as in 0.7: the MCP commands' guards are a mistake
guard, not a sandbox (D143, D149); a termination signal that reaches `manytalk mcp` before its
reader has seen the input's end is taken as one before the end, and the calls queued behind the one
under way are not answered (MCP's shutdown, which waits, finishes them); every collection stops the
world, compaction's pauses run 2 to 3 times a copy's, and the frozen code region folds new code in
only at a re-form; what 0.8 leaves out is the staged-conformance statement's
(`docs/conformance.md`). G.5's JIT-on reading below 8× and Level 0's predictor following the
image's layout were lifted in 0.8.1.

The release's full entry is in its tag: `git show v0.8.0:CHANGELOG.md`.

## [0.7.0] - 2026-11-29

ManyTalk 0.7, MCP's own release (ADR-035; the administrator's decisions D136, question 4, and
D148): the MCP commands with which Claude Code — or any MCP client — develops an application in a
live image, a preview in 0.6, are released, and the method cache chooses its sets by the selector's
identity hash (D153); the language, Level 0's two forms and the collector as in 0.6. For macOS on
Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in
0.6. The archives `manytalk-0.7.0-macos-arm64.tar.gz` and `manytalk-0.7.0-windows-x86_64.zip`,
which add `THIRD-PARTY-NOTICES.txt` (D154), replaced 0.6.0's (D45).

### Added

- **A read-only process takes writing over when the writer ends** (ADR-035 K.7; D140; 0.6.0's
  known limit): a second `manytalk mcp --project` or `serve --project` takes the project's lock
  once the writer stopped, crashed or was killed, and opens the change journal before it writes;
  `image_info` names the writer before (`tookOverFrom`).
- **Packages edited in the browser and taken in from disk** (ADR-035 K.3, K.4, K.8): Edit package…
  edits a package's requirements and comment, and `adopt_changes`, on the user's yes, and Load from
  disk… take a `package.st` changed on disk in through the package manager's checks.
- **A third-party notice in both release archives** (D154; ADR-021 G.1 as amended):
  `THIRD-PARTY-NOTICES.txt` beside `LICENSE`, which `scripts/package.sh` generates from the
  toolchain's own records (`tools/third_party_notices.py`), refusing a binary that links a crate, a
  version or a toolchain the notice does not cover. ManyTalk links no crates.io crate.

### Changed

- **The MCP commands are no longer a preview** (ADR-035; D136, question 4): `manytalk mcp`,
  `serve --mcp`, their tools (toolset 2), the plugin `manytalk`, recovery, supervision and the
  several writers as 0.6.0 brought them, with the additions above; the guide [Developing
  applications with Claude Code](docs/claude-code.md) is the release's.
- **The method cache: 1 024 sets of two ways, chosen by the selector's identity hash** (ADR-026 B.5
  as amended for 0.7.0; D153, D159), where 1 024 entries were direct-mapped by a hash of the
  receiver's class and the selector's address: on 0.6.0's image the reference suite's misses fall
  from 6.5 to 12.7 million to 1.90 to 1.91 million, and on the release machine the suites run at
  0.979 to 0.988 of 0.6.0's time.

### Fixed

- **The `Plain` loop's cost with the frozen code region** (0.6.0's known limit; D152, D153): the
  loop runs at `on` at 0.995 to 1.010 of its time at `off` on the release machine, where 0.6.0
  read 1.12 to 1.14.
- On Windows a same-size rewrite within one clock tick of the image's own write is no longer
  missed (ADR-035 K.8, J.7; 0.6.0's known limit): a stamp is trusted only when read two seconds or
  more after the file's last write.

### Security

- **On Windows the change journal is its user's alone wherever the project lies** (ADR-035 J.8):
  every start of `manytalk mcp --project` and `serve --project --mcp` checks and repairs its
  access; the guarantee is the journal's own, not the project folder's.

### Known limits

- The MCP commands' problems the administrator's walkthrough found (D155, D160) — among them a
  method whose source begins with a comment, written to a Tonel file the next start could not read
  (since 0.1.0) — and the token files a crash or `SIGKILL` left were fixed in 0.8.0 (WS-MC5,
  WS-K53). The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.7.0:CHANGELOG.md`.

## [0.6.0] - 2026-11-26

ManyTalk 0.6 (ADR-033's stage C, the engine plan's step RZB): the frozen code region — the image's
code laid out at the load in a region no collection copies or traces, on by default — with its
re-form; and, as a preview, the MCP commands with which Claude Code develops an application in a
live image. The language and Level 0's two forms as in 0.5; for macOS on Apple Silicon and Windows
11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.5. The archives
`manytalk-0.6.0-macos-arm64.tar.gz` and `manytalk-0.6.0-windows-x86_64.zip`, which add
`claude-code/`, replaced 0.5.0's (D45); the release was accepted by the administrator (D151).

### Added

- **The frozen code region** (ADR-033 stage C, G.1 to G.10 and H; the administrator's decisions
  D133, D135 and D136): the image's code — its methods and blocks, their literals, the Symbols and
  the completed values, 15.55 MiB for the kernel image — is laid out at the load in a region no
  collection copies or traces, no store barrier added, its code immutable by construction (G.4); on
  the release machine small programs copy 5 to 22 % of the MiB they copy without it at every
  collection. `--gc-frozen-code on|off` chooses; `RuntimeDiagnostics frozenCode` answers its record.
- **The re-form**, `RuntimeDiagnostics collectCodeGarbage` (ADR-033 G.7, H.9; D136), reclaims the
  methods replaced since the load and what only they reached, and folds the code installed since in.
- **The MCP commands, a preview** (ADR-035; D119, D122 and D136, question 4), released in 0.7.0:
  `manytalk mcp` over standard input and output (D127), `serve --mcp` on `POST /mcp`, 37 tools, the
  Claude Code plugin `manytalk` in `claude-code/` with its guide [Developing applications with
  Claude Code](docs/claude-code.md), recovery from the change journal and supervision (J, J.6).
- **Several writers on one image** (ADR-035 K; D139, D140 and D142 to D146): every code change is
  named after its writer, a write over another writer's version asks the user (D145), and the
  browser's views follow the image's code, a conflict opening a compare view (K.3; D147).

### Changed

- **The compaction's slide bounds its chains of waits** (ADR-034 A.4 as amended; D132), so that a
  heap that slides nearly whole no longer slides near one thread's rate (0.5.0's known limit).
- **A method is installed only in the class it was compiled for or a subclass of it** (D141;
  §28.3): `addSelector:withMethod:` refuses any other with `InvalidArgument`, before any effect.
- `manytalk serve` checks `Host` and `Origin` on every request before a token is read, and removes
  its token files on `SIGINT`, `SIGTERM` and `SIGHUP` (D134, D139).

### Fixed

- A settlement held at a scripted checkpoint resumes on the hold's release only (slice WS-K28;
  0.5.0's known limit, D128); on macOS a heap made after another was dropped in the same process
  no longer makes its semispaces resident whole (D130); a class whose class side overrides a
  message of the reflective protocol is browsed, edited and saved like any other (slices WS-K43,
  WS-K44; ADR-021 C.4 to C.6).

### Security

- **Trusted primitives take what they trust by identity, never by class or shape** (§28.2, §28.3,
  §4.13.3, §4.14.5; slices WS-K33, WS-K34 and WS-K40), and a request body or a WebSocket payload is
  read in time proportional to its length (slice WS-MC3b), both in every release since 0.1.0;
  connections that send nothing no longer take a server's descriptors or its accept (WS-RJ3).

### Known limits

- The `Plain` loop ran about 14 % longer with the region on the release machine, a collision in
  the method cache (D152; slice WS-PL1), fixed in 0.7.0 (D153). The region's own limits (D138) and
  the others that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.6.0:CHANGELOG.md`.

## [0.5.0] - 2026-11-21

ManyTalk 0.5 (ADR-034's build, the engine plan's step RC): sliding compaction beside 0.4's parallel
copy, the commit charge bounded on Windows, the collector's settings changed at run time and
application projects, with the language and Level 0's two forms as in 0.4; for macOS on Apple
Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.4.
The archives `manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip` replaced
0.4.0's (D45). ADR-034 was accepted as built (the administrator's decision D129).

### Added

- **Sliding compaction** (ADR-034 A; the administrator's decisions D102 and D104): a full
  collection may compact the heap in place — a parallel mark into a bitmap of live words, new
  addresses from prefix sums over regions and blocks (side tables of 2.2 % of the carved words, no
  forwarding word), the regions slid in the order their waits allow —, stopping the world as the
  copy does, with no barrier and the same layout at any thread count. `--gc-compact` chooses
  `never`, `auto` (the default, below) or `always`; `RuntimeDiagnostics collectGarbageCompacting`
  (D117) is a requested collection that compacts and gives memory back.
- **The collector's settings at run time** (ADR-032 B, D.4 and ADR-034 B.1 as amended; D120):
  `RuntimeDiagnostics copyThreads:` and `compactionSetting:`, which any code of the image may call.
- **Application projects** (ADR-035 B; D119, D121): a directory with a `project.st` whose packages
  build over the kernel's corpus (`--project <dir>`, `--kernel <dir>`); an extension of a kernel
  class adds only selectors the class does not understand (D121). The example is `examples/shapes`.
- **The System reporter** (slice WS-E10.2), **the browser's pane menus** (slice WS-E10.1) and
  **[the command line](docs/cli.md)**, a page of its own that `tools/cli_doc_check.py` checks.
- **The store site** (ADR-033 B; D101; slice WS-Z0): every store of an oop slot passes
  `SharedHeap::store_site`, shipped as a no-op, which the test build `barrier-verify` checks.
- The §34.4 baseline of 0.5.0 (slice WS-P11), the release gate's three checks 9.90×, 8.87× and
  6.12× cold; ADR-035 Proposed (D119, D122), its MCP endpoint in the image, not yet reachable.

### Changed

- **`--gc-compact auto` is the default** (ADR-034 B, C; D104, D113 and D116): a full collection
  compacts where its copy would not fit under the ceiling, so `--heap-limit` holds a live set up to
  about 98 % of itself where the copy held half; while the threshold stays within half the ceiling
  less a few MiB the heap copies as in 0.4. A ceiling is refused only below about 1.02 times the
  image, where 0.4 needed twice the image.
- **On Windows the ceiling bounds the commit charge too** (ADR-034 C.6, ADR-024 B.6; D124, D125):
  under `--gc-compact never` at `--heap-limit 1G` with a thousand attempts open 0.4 committed
  2.1 GiB with about 200 MiB touched, 0.5 about 1.1 GiB. `--zeroed-semispaces` holds half the
  ceiling a semispace, its commit the ceiling's, 2 GiB at most, where it was 4.3 GiB (D126).
- **Options that change nothing are usage errors**, exit status 2 (ADR-011 A's amendment; slice
  WS-K25); on Windows the default workers stay one processor group's processors less one (D123).

### Fixed

- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5,
  C.3, J.2; slice WS-K23): a test counted one grant too many, the commit right, since 0.1.0.
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4
  as amended; slice WS-R1P.10; 0.4.0's known limit): G.2's graph of 128 MiB pauses 5.19 ms at 15
  copy threads on the release machine, where 0.4.0 paused 375 ms.

### Known limits

- Where the heap compacts, its pauses are longer than a copy's (ADR-034; D104). A heap that slid
  nearly whole waited in one long chain and a leftover wake-up could pass a scripted checkpoint
  (D128), both fixed in 0.6.0 (D132, WS-K28). The limits that still hold are in 0.8.1's and 0.8.0's
  entries.

The release's full entry is in its tag: `git show v0.5.0:CHANGELOG.md`.

## [0.4.0] - 2026-11-17

ManyTalk 0.4 (ADR-032's build, the engine plan's step R1P): the parallel copying collector, with the
language, the tools and Level 0's two forms as in 0.3; for macOS on Apple Silicon and Windows 11 on
x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.3. The archives
`manytalk-0.4.0-macos-arm64.tar.gz` and `manytalk-0.4.0-windows-x86_64.zip` replaced 0.3.0's (D45).
ADR-031 and ADR-032 were accepted as built (the administrator's decision D111).

### Added

- **The parallel copying collector** (ADR-032 A to C; D93, D94): every collection still stops the
  world, and its copy is made by the stopped workers and the heap's copy threads together, under
  either executor and on both platforms, the program paying no barrier. Against the administrator's
  50 ms and 5 % (D92) the default passed every counted sample but one on three machines; the churn
  over 512 MiB live paused 32.87 ms a collection on the release machine, where 0.3 paused 232.67 ms.
- **The count-up at every start** (ADR-032 D.3 to D.8; D94 to D98), choosing the copy threads per
  collection, about 11 ms of a start on the release machine; `--gc-threads` and `--gc-placement` its
  overrides, `RuntimeDiagnostics copyThreads` its record. **The heap rule** (E; D92, D94): pauses
  near 2.5 % of the time under a ceiling of a quarter of physical memory, `--heap-limit` the ceiling
  and `--heap-fixed` the hold. `mt-platform`'s foreign functions on macOS and Linux (D.8).
- The collector's checks as the release gate's step 1d; the collector's evidence round in
  `RESULTS.md` (ADR-030, ADR-030A, ADR-031; D82 to D93), which parked the concurrent collector; the
  §34.4 baseline of 0.4.0 over two code layouts, D39's checks 9.66×, 8.84× and 5.27× cold (D110).
- The Level 0 levers' study, closed without building (ADR-029; D78 to D81); ADR-033 (zoning) and
  ADR-034 (sliding compaction) Proposed, and `docs/engine-plan.md`, the collector before the JIT
  (D82).

### Changed

- The reference executor copies with threads too, a collection falling at the same point of a run
  at any thread count, so a seed repeats (ADR-032 C); under either Level 0 form it copies at one
  thread. `RuntimeDiagnostics levelZero`'s record has 30 fields (ADR-029 K row 10).

### Removed

- The serial copy as a shipped path, kept for the tests and the oracle build (ADR-032 A.2); support
  for 0.3.x (D45).

### Fixed

- A frame's stack slots no longer kept its temporaries' old values alive once the frame was
  materialised into a `Context` (ADR-032 F item 1); four tests' assumptions (WS-K16, ADR-029 K row
  7, two of `Level0ProgressTest`'s), the runtime unchanged.

### Known limits

- One broad Level 0 test's ordering check failed one seed of 1000 in the Windows gate, the test's
  assumption (D111); fixed in 0.5.0 (WS-K19). The limits that still hold are in 0.8.1's and 0.8.0's
  entries.

The release's full entry is in its tag: `git show v0.4.0:CHANGELOG.md`.

## [0.3.0] - 2026-11-10

ManyTalk 0.3 (milestone M9; ADR-028): the reference language and restricted Level 0 behind
`--level0` as in 0.2, and broader Level 0 (specification stage 8) behind `--level0=broad`, off by
default (D74, D76); for macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10 as in 0.2. The archives `manytalk-0.3.0-macos-arm64.tar.gz` and
`manytalk-0.3.0-windows-x86_64.zip` replaced 0.2.2's (D45).

### Added

- **Broader Level 0**: while a method's pure sends run ahead on helper workers, the method runs on
  past its stores as a chain of at most eight segments, validated whole at an observation or a
  barrier, then released in issue order, or the first segment that can no longer be justified
  recovered and run again inline (§23.7, §24, §26); on 15 workers 3.05× for four and 4.84× for
  eight independent pure sends of 100 µs separated by stores. A predictor for segments learns by
  site (ADR-028 J.4).
- The stage-8 gate, `scripts/stage8-gate.sh`, the release gate's step 1c; the §34.4 baseline of
  0.3.0 over two code layouts, D39's checks 9.40×, 8.43× and 5.35× cold.

### Changed

- The interpreter's `step` has one outcome fewer in every mode's dispatch (D76): the `Plain` loop
  1.48 % faster with the flag off.

### Known limits

- `--level0`'s idle cost, about 3 % against ADR-022 G.5's 2 %, was accepted for 0.3.0 alone (D76,
  D77); 0.4.0 reads +3.29 %, to be read again in the tuning after the collector and the JIT (D82).
  The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.3.0:CHANGELOG.md`.

## [0.2.2] - 2026-11-07

ManyTalk 0.2.2, a patch release of 0.2 at the end of the round "the levers' follow-ups" (ADR-027;
D69): the language, the tools and the formats as in 0.2.1 (image format 1, bytecode 2, runtime
layout 10), for macOS on Apple Silicon and Windows 11 on x86_64. Thin and fat LTO were measured on
both machines and not kept. The archives `manytalk-0.2.2-macos-arm64.tar.gz` and
`manytalk-0.2.2-windows-x86_64.zip` replaced 0.2.1's.

### Added

- `--zeroed-semispaces`, a run-time option of the Windows build, off by default: both semispaces
  committed at once, about 4 GiB per process (D62, D69).
- The §34.4 baseline of 0.2.2 over two code layouts: D39's checks 10.02×, 8.75× and 5.51× cold.

### Changed

- On Windows alone the heap's access path: a semispace's reservation lends the words below its bump
  pointer, so that a word access no longer calls into the platform crate; on the administrator's
  Windows machine the interpreter's loops at 0.726 and 0.723 of the round's base at two code
  layouts, the reference suite at 0.794 and 0.793. The release machine's code is unchanged.

The release's full entry is in its tag: `git show v0.2.2:CHANGELOG.md`.

## [0.2.1] - 2026-11-06

ManyTalk 0.2.1, a patch release of 0.2 at the end of the round "the platform levers" (ADR-026;
D62), after the platform study (ADR-025, measuring only): the language, the tools and the formats
as in 0.2.0 (image format 1, bytecode 2, runtime layout 10), for macOS on Apple Silicon and Windows
11 on x86_64. Two of the round's five levers are kept; the heap's access path (D65), the segment
heap and a larger method cache were measured and not kept. The archives
`manytalk-0.2.1-macos-arm64.tar.gz` and `manytalk-0.2.1-windows-x86_64.zip` replaced 0.2.0's.

### Added

- The platform study's kit, `tools/platform_study.py` and the bench `platform_costs`, and its
  readings on the release machine and the administrator's Windows and Linux machines, with the
  placement follow-up, in `crates/mt-conformance/benches/RESULTS.md` (data, not checks).
- The §34.4 baseline of 0.2.1, for the first time over two code layouts: D39's checks 9.76×, 8.72×
  and 5.52× cold.

### Changed

- The release build in one codegen unit (D64): the interpreter's loops at 0.956 and 0.927 of the
  round's base at the release machine's two code layouts, a clean build about 2.1 times as long;
  development's optimised commands build with `--profile optimised`.
- On Windows a timer thread ends the monotonic clock's sleeps (D62): `SystemClock sleepMillis: 1`
  lasts about 2 ms in place of the system's 15.6 ms tick.

The release's full entry is in its tag: `git show v0.2.1:CHANGELOG.md`.

## [0.2.0] - 2026-11-02

ManyTalk 0.2 (milestone M8; ADR-022 to ADR-024): the reference language as in 0.1, and restricted
Level 0 (specification stage 7) behind `--level0`, off by default (D49); for macOS on Apple Silicon
and, new, Windows 11 on x86_64. Runtime layout version 10, so an image of 0.1 is rebuilt; image
format 1 and bytecode 2. The archives `manytalk-0.2.0-macos-arm64.tar.gz` and
`manytalk-0.2.0-windows-x86_64.zip`.

### Added

- **Restricted Level 0**: a send of a pure method may run ahead on another worker as a speculative
  attempt, its result waited for where it is first used; an attempt reads only immutable data and
  what it allocated, anything else dropping it before any effect and the send running again in its
  place (§21.4). The stage-7 gate, `scripts/stage7-gate.sh`, checks it against the reference
  executor; on 15 workers four and eight independent pure sends of 100 µs ran 3.1× and 5.1× faster.
- **Weak references** (ADR-023): `WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary` and
  `Ephemeron`; the symbol table drops the Symbols nothing uses, and an idle actor nothing reaches
  is reclaimed.
- **The Windows version** (ADR-024; D52): `manytalk.exe`, Windows' system calls behind safe
  wrappers in the crate `mt-platform`.
- Durable browser sessions (D42), Implementors and Senders, the Workers column (D43) and the tools
  0.1 left out; a literal `under:` plan built once; retired region tags issued again.

### Known limits

- Broader Level 0 was left out (in 0.3.0), and a short sleep on Windows lasted the system's 15.6 ms
  tick (resolved in 0.2.1). The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.2.0:CHANGELOG.md`.

## [0.1.0] - 2026-10-28

ManyTalk 0.1 (milestones M0 to M7; ADR-001 to ADR-021), the first outcome of the mission
statement: a Smalltalk image corpus and a VM for macOS on Apple Silicon, the reference language of
the Foundation Specification, stages 1 to 6 under both executors, Level 0 disabled; bytecode 2 and
runtime layout 9. The archive: `manytalk-0.1.0-macos-arm64.tar.gz`.

### Added

- M0 to M6 (2026-10-17 to 2026-10-23), stages 1 to 6: the corpus compiled by the Rust compiler
  into an image, the interpreter and process-owned regions behind the access barrier (M1); the
  seeded reference executor and the parallel executor, futures, tasks and shared storage (M2);
  actors (M3); structured execution with grants, borrows and allocation leases (M4); transactions
  (M5); closed parallel transactions (M6).
- M7: the in-image compiler at the bootstrap fixpoint (`manytalk verify --fixpoint`), code
  modification through `PackageManager`, the editing browser, the staged-conformance statement and
  the release gate, `scripts/release-gate.sh`, its three checks at 10.26×, 8.81× and 5.72× on the
  release tree.

### Known limits

- Restricted Level 0 and the Windows version came in 0.2.0, broader Level 0 in 0.3.0; 0.2.0 also
  built the tools cut to 0.1.x, a literal plan built once, the region tags' reissue and a cheaper
  member of a large structured operation, and closed the administrator's 8× target (D46). The limits
  that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
