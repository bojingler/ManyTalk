# ADR-040: Restarts and their transfers — the restart stack in marked activations, one rule for the signal of an exception, and transfers that leave a transaction carrying values and blocks

Status: **Accepted** (2026-12-24)
Date: 2026-12-24
Spec: §5.5 (all of it), §18.4, §18.5, §8.3 to §8.5, §16.2, §16.5, §16.7.13,
§16.7.15, §19.3 to §19.5, §19.9, §27.6, §20.14, §6.8.1, §6.8.3; the required tests
F-34.3-628 to F-34.3-689. ADR-003 (frames, unwinding, its amendments of slices WS-EN and WS-CX),
ADR-005 (closures and contexts), ADR-018 E.6 (a scope's exit), ADR-019 A.6, B, C.3, C.6 and L,
ADR-020 B.2, G and F (layers), ADR-036 B.10 (the frame's layout). Its companion is ADR-041 (restart
offers: §19.12). Amends, with the code: ADR-003 (`Pending`, the markers), ADR-019 A.6, B.5 and L.1,
ADR-020 G.3 and G.4.

## Context

**What is new.** A restart is a named recovery that code establishes around a block and that a
handler chooses while the signal point is still live (§5.5). A handler can already return, retry,
resume and forward; it cannot choose a recovery that lies between the signal and itself. §18.5 adds
what happens when the chosen restart lies outside a transaction that the handler is in: the
transaction is discarded, and the arguments travel out of it. The completions of a handler
(`return:`, `retry`, `retryUsing:`, `resume:`) become the same transfer.

**What the runtime does today** (0.9.2):

- `on:do:` and `ensure:` are ordinary methods whose activations carry a marker
  (`mt-process/src/frame.rs`, `Marker`; `send.rs` stamps it from the primitives `handlerMarker` and
  `unwindMarker`, which never succeed). A handler search and an unwind walk the frames and read the
  markers and the argument slots. Nothing is pushed on a stack of its own, so a rollback, a retry, a
  migration and a new process need no rule for handlers.
- `signal` pushes the native frame `HandlerSearch { exception, cursor }`. An accepting handler turns
  it into `HandlerRun { exception, handler }` and is recorded in `Process.handlers`. Where no
  handler accepts, the frame goes and the body of `signal` runs: `^ self defaultAction`.
- `outer` pushes a second search below the active handler. `pass` is `self resume: self outer` for a
  resumable exception and `self outer` for any other.
- An unwind carries a `Pending`: `Return`, `HandlerReturn`, `Retry`, `Resume` or `Terminate`. At the
  boundary frame of a transaction or a layer a crossing failure and a cancellation discard; every
  other transfer commits or merges (`transactions.rs`, `step_atomic_exit`, `step_nested_exit`).
- What crosses an abort boundary is an exception, encoded before the rollback outside the attempt's
  chunks and rebuilt after it (`mt-tx/src/export.rs`, `mt-facilities/src/failure.rs`).

**What the new text finds wrong there**, apart from the missing facility:

1. `pass` signals nothing (§5.5.5). Today it runs an `outer` signal, which a restart must be able to
   tell apart: a restart that the passing handler established would be visible to the next handler.
2. `outer` on a non-resumable exception is `pass`. Today the forwarding handler continues when the
   default action returns.
3. A completion that leaves a transaction commits it. §18.5 discards it.

## Decision

### A. The restart stack is the marked activations

`BlockClosure` gains, beside `on:do:`:

```smalltalk
aBlock withRestart: aName do: restartBlock
aBlock withRestart: aName report: aText do: restartBlock
```

and ADR-041 adds the two forms with `offering:`. They are ordinary keyword messages; there is no new
syntax (D6). Each checks its arguments and then sends one private method, whose activation is the
establishment:

```smalltalk
privateWithRestart: aName report: aText offering: aDeclaration do: restartBlock [
	<primitive: #restartMarker>
	^ self value
]
```

`restartMarker` never succeeds. Once its arguments are checked, it stamps the activation with the new `Marker::Restart`, as
`handlerMarker` stamps `on:do:`. The name, the text, the declaration and the block are the argument
slots 0 to 3. `Marker` stays 2 bytes, `NativeKind` 48, `Frame` 160 (ADR-036 B.10).

- **Before the protected block runs** the public methods refuse, with `InvalidArgument`, a name that
  is no Symbol, a report text that is no completed text, a restart block that is no block, and
  (ADR-041) a declaration that is unsupported or whose length differs from the block's arity. A
  local restart declares its parameters by its block's arity alone.
- **The runtime checks the four arguments itself** (amended 2026-12-27; `Interpreter::establish_restart`), as
  it marks the activation, whoever sends the message. It asks for the class and for a completed value, never
  the object: a name, a Symbol; a report, nil or a text, of a class below String too; a declaration, nil or one
  as `checkedDeclaration:` answers it, of as many parameters as the block has; a block. Anything else is
  `InvalidArgument`, and nothing is established. The slot of the name holds the interned Symbol; a name to choose
  by, a handler's or an answer plan's, is compared as the interned one too. What the public methods check before
  only gives the better message. A method that names the primitive and has another number of arguments is no
  restart.
- **The rules of §5.5.2 follow from the frames.** A new process has no frame, so its stack is empty,
  an inlined callback included, which runs as a process of its own. An establishment ends with its
  activation. A rollback and an internal retry drop the frames and run no `ensure:` block (§5.5.8):
  neither the process checkpoint nor the attempt checkpoint changes.
- **Nothing on a fast path changes.** A marker is read by a signal, an unwind and a return into a
  marked frame, as before. The JIT's inline caches take no marked activation, as today.

**Rejected: a vector `Process.restarts`.** It would need a rule at every place where frames go away,
an entry in both checkpoints, a trace, and an order relative to the frames, because visibility
compares a restart's position with the signal point and with the boundaries.

### B. The signal of an exception

A **signal frame** of exception *e* is one of:

- the native frame `HandlerSearch { exception: e, … }`, but for that of `isNested`, or
  `HandlerRun { exception: e, … }`;
- the activation of the body that runs when no handler accepted, stamped `Marker::DefaultAction`,
  whose receiver is *e*.

Each says whether it was pushed by `pass`: `SearchBy::Pass` in `HandlerSearch` (which also tells `outer`
from `signal`, ADR-019 L.1), `RunsFor::PassedSignal` in `HandlerRun` and in the marker's payload byte. The
new primitive `exceptionPass` pushes a search that carries it.

> The signal of an exception is its innermost live signal frame that is not a `pass`.

**Whether the signal can be resumed is recorded in its frame** (the administrator's decision of
2026-12-25). §5.5.5 tells a handler to ask `isResumable`, so the answer has to be reliable: a class that
computes it is asked once, as the signal begins, and the answer holds until the signal ends.

- *When.* The first step of the search asks, before the first handler. For a reconstruction the answer is
  no (§18.3), and nobody is asked. A method that does nothing but answer `true` or `false` is read; every
  other one is sent, above the search, as `handles:` is. Only `true` is a yes. What the method signals or
  waits for happens at the `signal` send, in its handler environment.
- *Where.* `HandlerSearch { resumable: Option<bool> }`, `None` until the answer is there, and
  `RunsFor::OwnSignal { resumable }` in `HandlerRun` and `Marker::DefaultAction`. The signal of an `outer`
  takes the answer over; `pass` has no signal and no answer. `signal` again begins a signal that asks
  again. The record goes with the frame, so a rollback and a retry need no rule for it. In the exception
  it would need a slot, an undo entry in a transaction, and a rule for the second signal.
- *Who reads it* (`Process::signal_resumable`). The offer, which may send nothing (ADR-041 C), `restarts`,
  and every send of `isResumable`: `exceptionIsResumable` runs before whichever method the lookup finds,
  answers for a signalled exception what the frame says and `false` for a reconstruction, and fails into
  the method otherwise. It does so while the signal is asking, or the method would never run, and outside
  a signal, where the class's own answer is the only one.
- *How it comes before the method.* `Interpreter::resolve_method`: a miss of the method cache resolves a
  method found for `isResumable` that names no primitive to this one, as it decides about `hash` (§1.7.4).
  A hit pays nothing, compiled code and Level 0 take their target from the same resolution, and the method
  stays as it was compiled: an image needs no rebuilding, and `verify --fixpoint` finds no difference. The
  rule holds for every class, because the lookup does not know what a class is for. For an object that is
  no exception the primitive fails, and its method runs. A primitive that the method names itself wins, and
  such a class answers a direct send for itself each time. `resume:`, `outer` and `invokeRestart:` go by the
  record even then: they send `Exception >> isSignalResumable`, which names the primitive. Where there is no
  record its answer is `false`, and the class is not asked: outside a signal the three signal `CannotReturn`
  (§5.5.6), which no error of a method `isResumable` may precede, and while the signal is asking nothing has
  said yes.

*Rejected:* a check at every send, as for `=`, which takes the method from the class; the primitive in the
compiled method, which both compilers would have to agree on; asking when somebody wants to know, because
an offer may not ask, and a handler could change the answer between its question and `resume:`.

*Cost:* a lookup along the superclasses and two instructions read, for each signal; for a class that
computes, one send, also where nobody asks.

Everything in §5.5.5 and §5.5.6 is read from that one rule (`Process::signal_of`):

| Question | Answer |
|---|---|
| Signal point | The position of the signal's frame |
| Visible restarts | The live `Marker::Restart` frames below that position, innermost first |
| `resume:` returns at | The send that waits below the signal's frame: `signal`, or `outer` |
| Handler that completes | The latest activation of *e* in `Process.handlers`, as today |
| `pass` | A search below the active handler that leaves the signal as it is |
| `outer`, resumable | A search below the active handler that is a signal of its own; when it returns its frame is gone and the earlier signal is the signal again |
| `outer`, non-resumable | `pass` |
| Is the signal active? | There is such a frame in this process; else `CannotReturn` |

A `pass` frame always has its signal beneath it: that of the innermost handler of the exception which runs below
it and has not ended. So the frames need no reference to one another. *Corrected on 2026-12-27:* this
said the innermost signal, and that can be a later one. The handler signals the exception again, the default
action of that signal runs a handler of what it signals itself, or its search runs a predicate, and there the
exception is passed. The value went to the later signal, and the handler block went on after its `pass`. Now the
walk passes over the signals above the `on:do:` of the handler, or of the predicate, whose code sends
(`Process::signal_from`). A default action that sends `pass`, itself or in a handler that it has set up, is no
such code. The text does not speak of it. It keeps its own signal, which lasts as long as the action does
(§5.5.6), and the handlers below the running one are asked; where none runs, it is `CannotReturn`.
`resignalAs:` is relative to the handler too and goes to the same signal (`Process::signal_handled`), and so
does `MessageNotUnderstood >> sendAgain` (D243), the same transfer with a block that sends the message once more. `resume:`
and the restarts go by the innermost signal, as while an `outer` lasts (§5.5.5).

**The standard restart** is not a frame. It is visible exactly when *e* is resumable and no
reconstruction (`Interpreter::non_resumable_kind`), it takes one argument, and `invokeRestart:
#resume with: v` is `resume: v`. It is first in `restarts` and shadows an application's `#resume`.
The second signal of a handler has a signal frame of its own, so it never sees the standard restart
of the first (F-34.3-639), and the first stays resumable through its own exception (F-34.3-640).

**The default action.** A signal lasts until its expression returns or is unwound (§5.5.5), so it is
active while its default action runs: `restarts`, `invokeRestart:with:` and `resume:` work there.
The operations that need a handler find none and signal `CannotReturn`, `resignalAs:` among them:
re-signaling is defined relative to the handler that performs it (§5.5.5). What the default action
answers is the value of the signal expression: of `signal`, of a resumable `outer`, and after a
`pass` of the signal that was passed (question 1).

### C. Live frames

Handlers, restarts and signals of an execution end when its cancellation transfer begins (§8.3), those of
a transaction scope when its abortive exit begins (§18.4), and those of a process or of a task scope's body
when its unwinding by a failure begins that nobody has handled (§5.4, §10.8; ADR-003, amended 2026-12-25).
Their frames are still on the
stack while a cleanup block runs. One walk decides for all of them:

> `Process::live_frames_below(from)` answers the indices below `from`, innermost first, without the
> ended ones. At the `UnwindContinue` frame of a cancellation's cleanup it ends. At that of an
> abortive exit it goes on at the abort boundary of the scope being left, and what lies beyond stays
> visible. At that of a failure it ends, or goes on at the boundary of the task scope whose body fails. It begins at the top or at a live frame, since it must pass the frame that tells the exit.

The handler search, that of `isNested` included, `signal_of`, the lookup of the active handler and
the restart walk all use it. The handler floor brings the walk (§8.3, §18.4; ADR-003 amended there);
this decision only adds readers. An ended signal has no live frame.

*Whom a signal of a handler block asks (0.11.0; §5.5.5; the administrator, 2026-12-26).* The handlers that the
block has set up, then those that enclose the `on:do:` of its handler. The block runs at the signal point, so
on the stack the handlers between lie below it, and up to 0.10.0 they were asked: a handler that had been
passed over took the errors of the one that was chosen. `Process::search_frames_below` is the walk of live
frames with one mark more. At a `HandlerRun` frame, which names its handler, it goes on from the `on:do:`, and
what it comes to before that is passed over. The search leaves out the handlers there, and
that of `isNested` with it. It leaves out nothing else:

- *A boundary* applies before a handler outside it is asked. An `Error` of a handler outside a task scope, whose
  block runs on top of the body, makes the body fail (§10.8), and what leaves a transaction crosses it (§18.2).
  The scope failure is a signal of its own, and since the block has been unwound by then, the handler that
  raised the `Error` may take it.
- *An answer plan* of a block between is asked. The signal arises in the governed block, as that of an `outer`
  does (§19.12.4).
- *Restarts* are seen from the signal point (§5.5.3); `restarts_below` keeps its own walk.

The frame decides, not who has sent the message. So a cleanup block within the handler block belongs to it,
and a cleanup that runs as the handler leaves does not: the frame has gone. The frame of a handler that has
outlived its signal counts, though it has ended (below).

*What an exception selector signals* (*since 2026-12-30*; §5.5.5, the administrator; F-34.3-907). `handles:` is a
send of the program's, and nothing keeps a program from writing `on: nil do:`. Its error, or a signal of a `handles:`
method, asks the handlers established within that evaluation and then those that enclose the `on:do:`, as a signal of
the handler's block does. Up to 0.11.0 it was offered to the same handler again, and so on without an end. The walk
goes on from the cursor of the `HandlerSearch` frame, which is at the `on:do:` that is being asked, and it leaves out
the handlers above that. The boundaries, the plans and the restarts between stay, as above. An `on:do:` checks
nothing when it begins: `on: nil do:` around a block that signals nothing answers its value. The same frame can have
something above it that is no question, since the runtime signals there too: a hold's error at the offer point, where
the last handler has answered already. So the frame says whether it is asking (`asking`), and only then the walk
passes anything over.

*`isNested` asks by the same search* (*since 2026-12-31*; R-5.5.5-01). It answers whether `outer` would find a handler, and
up to 0.11.0 the corpus did that: it got the selectors of the enclosing handlers from a primitive and sent `handles:` to
each. No search was at work then, and nothing on the stack said which `on:do:` was being asked. So the error of a
selector was offered to the handlers around the `isNested` and to the handler of that very `on:do:`. Now
`exceptionIsNested` pushes a `HandlerSearch` begun by `SearchBy::IsNested`, whose cursor and mark `asking` are those of any
other. It asks the handlers that `outer` would ask, in the same walk, and answers `true` at the first that takes the
exception, or `false` at the bottom or at a boundary that holds the exception. It runs no handler and no default action,
crosses no boundary and asks no answer plan. It signals nothing, so the frame is no signal frame (B): what the selector does
to the exception concerns the signal and the handler that it had. Three rules hold for its questions with that, as for those of
a signal: a `^` of the selector is one of its handler (§10.8; `return_stops_at`), a selector runs for its `on:do:` and not for the
initialization rule that asks (§4.9.5; `rule_restricts`), and only `true` takes the exception. It also ends the pauses of step
meters above the `on:do:` that it asks (`Process::end_pauses_above`; ADR-019 B.12), and the block that goes on after the answer
is counted. A mark on the activation that sends `handles:` would have needed a place in the frame and a second reader in each of these walks. A selector that sends
`isNested` to an exception it is asked about can ask itself, without an end; that is the program's own recursion and
stays one. `exceptionEnclosingSelectors` stays until the next runtime layout, for the kernel of an image that 0.11 built.

*What a default action signals* is searched from the signal whose default action it is. After `outer` of a
resumable exception that is the `outer` expression, in the handler block. `pass` signals nothing, and a handler
that only passes on changes nothing: at the frame of a default action that says so (`RunsFor::PassedSignal`)
the walk goes on from the signal that was passed, as if no handler had accepted it. Even a handler that has
passed it is asked (the administrator, 2026-12-26), one or several in a row, though its
`on:do:` is marked as active: the walk finds each of its blocks on the stack below the frame of a default
action for the signal that the block has passed (`Process::has_only_passed`). The frame alone says so, and no mark
has to be taken back where a restart leaves the action for that very block. A handler can so run a second block
above its first, each with a frame and an activation of its own; `Process::prune_handlers` leaves the `on:do:`
active until the last has gone. A handler
whose block raised the exception in the first place has not passed it and still runs. After a crossing
the signal is the reconstruction, at the entry of the transaction.

*In the body of a task scope* that the handler has entered (§5.5.5, §10.8; the administrator, 2026-12-27;
F-34.3-886), the passed signal lies outside. The walk passes over the handlers in the body, and the boundary applies
before one outside is asked: an `Error` of the default action makes the body fail, unless the action has set up a
handler of its own. A `Notification` goes on to the handlers from the signal point. Where the exception has crossed a
transaction in the body, the walk begins at that transaction's entry, in the body, and asks a handler there. The
passed exception itself (F-34.3-887) goes on at the `on:do:` of the handler that passes it, so a body that this handler
has entered does not hold it, an `Error` neither, nor one that has become a `TransactionFailure` on its way. Where no
handler from there on accepts it, the innermost such body fails with it, before an outer body or the process does.
No code changed for this: the specification says now what the runtime does.

> **Known cost.** A search is linear in the frames below the signal, however many handler blocks run or
> handlers stand there. It is not where n handlers have passed an exception and its default action signals
> another one. Frames that this second signal looks at where nobody takes it (counted on 2026-12-27):
>
> | n | 0.10.0 | 0.11.0 |
> |---|---|---|
> | 10 | 54 | 823 |
> | 100 | 504 | 66,658 |
> | 1,000 | 5,004 | 6,516,508 |
>
> *The rule* accounts for n questions: after `pass` even the handler that passed may be asked (§5.5.5), and
> 0.10.0 asked none of them. *The walks* account for the rest. For each of these handlers `has_only_passed`
> looks for its blocks from the `on:do:` up to the top, then from the block up to the default action
> (`has_passed`), and from there down through all the passes to the signal (`signal_from`). One walk would do,
> from the top down: it comes to a default action first, then to the blocks that have passed, then to their
> `on:do:`, and can note for each handler whether all its blocks have passed. The note would have to last for
> the whole search, which goes on at the last handler after each question. It is left out because the case needs
> a default action that signals, below many handlers that pass.
>
> Two other costs grow with n² in 0.10.0 too. `Process::prune_handlers` looks at every handler that runs
> whenever a method returns, so a search that asks m handlers below n running ones takes about 7 · m · n such
> looks. And `begin_outer` asks with every `pass` whether the signal can be resumed (`signal_resumable`), which
> walks back to it: an exception that 1,000 handlers pass one after the other takes a million frames in all.

*A handler that outlives its signal (0.10.0; §5.5.5, §10.8).* A handler from outside a task scope takes a
signal of a failing body's cleanup, and the body fails again in the handler: the signal ends, the handler goes
on. If the same exception has an earlier signal outside the scope, that one is live, but it is another handler's.
`resume:` and the value of a `pass` go to the signal that the handler handles, so the earlier one is not found
in its place, and the operation is `CannotReturn` (§5.5.6). It was found at first: the resumption left the
scope, and the failure was lost without a word. The rule: **the innermost handler of the exception that runs
and has not ended decides.**

- Its own signal has ended: the exception is in no signal. `return:`, `retry` and `retryUsing:` need the
  handler alone and work.
- `pass` brought it there: it has the signal that was passed. That one may lie outside the scope and be live.
- A handler that has ended itself, because it lay in the body or in the abandoned transaction, is passed over,
  and the one before it decides, with its signal (§18.4, the table on what an exit ends).

`signal_of` sees this on its one walk, at the ended `HandlerRun` frame, which names its handler, and stops
there. `signal_passed_by` looks for a signal in the same way, and so does `goes_on_with`, which asks whether a
search belongs to the first signal of the exception above a delivery. *Corrected on 2026-12-27:* it
counted the signals there and wanted one. After an exit the frames of a second signal are still on the stack
while a cleanup block runs, and a `pass` of the first one there asked a handler that is passed over (§18.5).
*Rejected:* to count the live ones. The delivering signal can have ended too, and a new `signal` in the cleanup
block would pass for it.

### D. Inspection

| Message to an exception | Answer |
|---|---|
| `restarts` | An Array of `RestartDescription`, one for each selectable restart, innermost first |
| `hasRestart: aName` | Whether one has that name |

`RestartDescription` is an immutable value: `name`, `reportText`, `parameterCount`, `parameters`
(ADR-041's declaration, `nil` for a local restart), `isOfferable`, `isStandard`,
`abandonsTransaction`. It names no block and no activation.

The primitive `exceptionRestarts` answers the application's restarts as rows, one for each name; the
corpus puts the standard restart in front and makes the values. `abandonsTransaction` is true when an abort boundary
lies between the restart's frame and the signal's frame. A transaction that the handler entered
since lies above the signal's frame and is not counted (§18.5). The primitive reads no slot of the
exception, so an exception of another process answers `CannotReturn` and not `OwnershipError`
(F-34.3-645).

Reflection on another process's restart stack is a permission of §5.5.3, not a duty. It is not
built.

### E. Invocation

`invokeRestart: aName`, `invokeRestart:with:` and `invokeRestart:withArguments:` select and
transfer:

1. The signal is looked up. None: `CannotReturn`.
2. The innermost visible restart of the name is taken. None, or an arity that differs from the
   number of arguments: `RestartSelectionError` at the point of call. Nothing has unwound.
3. Where an abort boundary lies between the current frame and the restart's frame, the arguments are
   extracted (section F).
4. `Interpreter::unwind` takes the new `Pending::Restart { frame, arguments }`, whose operands are
   of the kinds of `Pending::Return`'s. Its floor is the establishing frame. Cleanups, a task
   scope's exit (as for a valid non-local return) and boundaries act on it as on every transfer.
5. At the end the frames above the establishing one go, its marker is cleared, its operands are
   dropped, and the restart's block is activated above it. The block's value takes the place of the
   value of `self value`, and the activation returns it.

After step 5 the stack is that of the establishment point: the handler that chose has gone and its
`on:do:` is armed again where it lies outside. The restart itself is no longer live, so its block
can establish it anew.

`RestartSelectionError` is an `Error` with a typed escape schema (`messageText`, `restartName`). The
corpus signals it: the primitive answers `nil` for a name that is not there and the parameter count
for a wrong number of arguments, so the runtime needs neither the class nor a well-known position.

### F. A transfer that leaves transactions

`HandlerReturn`, `Retry`, `Resume` and `Restart` are **transfers of a choice**. Where the target
lies beyond an abort boundary, they abandon each scope they leave. A `^` out of the block still
commits.

**F.1 Extraction, at the point of call.** Before any unwinding, the value, the replacement block or
the arguments are extracted for all boundaries at once.

- *Which allocations are discarded.* Attempts and layers draw their labels from one counter, so in
  one process an inner scope's label is larger than that of every scope around it. With `L` the
  label of the outermost scope the transfer leaves, an object is discarded with the transfer exactly
  when `Heap::attempt_of` answers a label not below `L`.
- *Where the copies go.* Into the domain that will receive them: outside the attempt when the
  transaction itself is left (`AllocRequest::outside_attempt`), in the chunks of the scope that goes
  on when only layers are (`alloc_in_enclosing_label`). So a retry of that scope discards them as
  well.

| What is met | Result |
|---|---|
| An immediate, or an object that is not discarded | Itself (§19.4). The transfer stays in its process, which holds the reference already |
| A discarded completed value | A copy of the same class and representation, its components by this table, each once (§19.3) |
| A discarded ordinary block, as an argument, a value, a replacement block, in a binding of such a block, or as the receiver of such a block | A new block (F.2) |
| Any other discarded object, a block inside a value included | `TransactionBoundaryError` at the point of call; nothing has unwound |

An argument is never cut. The reporting limits of failure descriptions do not apply; what bounds an
extraction is storage, and a shortage is the ordinary resource failure at the point of call (§27.6).

**F.2 Blocks.** A closure holds its code, its defining `Context` and its receiver (ADR-005). A
context is placed with the label its activation ran under (ADR-019 C.3, ADR-020 B.2), so F.1's test
on the context tells whether the activation was entered inside an abandoned scope.

- A context from outside stays the block's context: same bindings, whose contents the rollback
  restores, same home.
- A context from inside is replaced by a new one with the same code and the same frame number and
  generation. It holds, extracted by F.1, the slots that the block's capture manifest names
  (§6.8.3), and `nil` in every other slot. The activation it names is gone after the transfer, so a
  `^` through it signals `CannotReturn` (§5.4).
- The receiver is extracted where the manifest says that the block or a block nested in it uses it,
  and is `nil` otherwise. `self`, `super` and an instance variable are uses (`codegen.rs`,
  `mark_self_use`).
- One table per extraction maps old blocks and contexts to new ones. Blocks that shared a binding
  share the new one, and a block that refers to itself does so again.
- *As built* (`mt_tx::transfer`): one plan for all operands of a transfer. It is made before anything
  is allocated, without recursion, and refuses there. Then every object is allocated, and then
  blocks and contexts are filled, since they refer to one another in cycles. The plan reads the
  manifests through `mt_interp::capture::captures`. A context met as a value, which is
  `thisContext`, is refused like any other identity object, also where a carried block closes over
  the same activation. So is a safe callable made inside (§6.9.2), and a block whose code the scope
  made. A `WriteOnce` or a `SharedStorage` cannot be made inside (§16.6). The environment of a safe
  callable's invocations is a context like the others, and stays read-only.
- Reflection shows what was carried. In a rebuilt block, `thisContext` is the new activation of the
  block, its `receiver` is `nil` where the block does not use its receiver, and `tempNames` answers
  the captured names as before. Its `home` is the rebuilt context, which is a dead one (§28.1): it
  identifies the same process and method. In 0.10.0 a read of its receiver, sender or variables
  answers what was carried, else `nil`. That is the state of this version and no rule: §28.1
  refuses such reads of a dead context (F-34.3-600), which is built after 0.10.0, and no test pins
  the answers until then. The other reader of contexts is the stack that a failed evaluation of the
  web tools answers. It lists classes and selectors, and shows `UndefinedObject` for a receiver that
  was not carried. There is no debugger (ADR-021 D.5).

**F.3 No reconstruction after the rollback.** What F.1 builds is the final object. No reference
leads to it but the transfer's, so no program can observe or change it before the restart's block
runs, and it is fixed at the point of call. §18.5 permits this: "An implementation may secure the
capacity that reconstruction requires during step 1." Nothing is then allocated between the rollback
and the block, and the failure of §18.5 "Reconstruction failure" cannot arise (question 4). Two fault
operations of the fault-injection build show it. `#transferExtract` fails an allocation of the
extraction, the Array of a restart's arguments included (`Interpreter::alloc_extracted`).
`#transferPerform` fails one of the process between the first rollback and the end of the unwinding
(`mt_ledger::set_transferring`), and finds none unless a cleanup block makes it. The alternative, a
description rebuilt after the rollback, needs a second format beside failure descriptions, a further
reason code and a reservation for each transfer, and gains nothing a program can see.

**F.4 At each boundary**, innermost first, once its cleanups have run:

- *a layer:* `discard_layer`, `#nestedRolledBack`, then the unwind goes on. The layer's reads stay
  in the record's read set, as after a failed layer. They are the evidence of §16.7.15: a commit
  that finds one of them invalid retries the whole attempt, the restart's block and what it wrote
  included.
- *the attempt:* the read set and the code epoch are validated first. An invalid attempt retries,
  and the transfer goes with its frames (§16.5, §16.7.13). A valid one is rolled back; after
  `#atomicRolledBack` the unwind goes on in the receiving domain.

**F.5 A cleanup block on the way.**

| It | Effect |
|---|---|
| handles its own signal | The transfer continues |
| signals, and nothing in it accepts | The failure takes the transfer's place and crosses the boundary (§18.2) |
| invokes a restart, or completes an exception, beyond the boundary | The new transfer takes the place of the old one when its unwinding begins |
| executes a `^` that leaves it | The return is dropped, the cleanup ends, the transfer continues |

The first three need no code: the frames of the pending transfer are dropped with those above the
new target. The fourth is the handler floor's.

**F.6 Forwarding from inside.** `pass` and `outer` of an exception whose handler lies beyond a
boundary cross it as a failure. The reconstruction is signalled at the entry of the transaction, so
the restarts visible to it are those around that entry. Its handler search begins below the
forwarding handler. The position of that handler therefore travels with the crossing, and a search
that begins below a handler first looks for an open abort boundary between itself and that handler,
which is the next one to cross.

**F.7 The hook.** `TxHooks` (ADR-019 A.6) gains `extract`, which takes the operands, `L` and the
receiving label and answers the final operands or the refusal. The body is `mt-tx/src/transfer.rs`.

### G. Primitives, layout, versions

| Primitive | Method | Effect |
|---|---|---|
| `restartMarker` | `BlockClosure >> privateWithRestart:report:offering:do:`; checks its arguments (section A) | pure |
| `exceptionRestarts` | `Exception >> primRestarts` | process state |
| `restartInvoke` | `Exception >> primInvokeRestart:withArguments:standard:` | process state |
| `exceptionPass` | `Exception >> pass` | process state |
| `exceptionAnswer` | `Exception >> primAnswer:`, the value of a default action after `pass` or `outer` | process state |
| `exceptionIsResumable` | before every method `isResumable` (section B): false for a reconstruction, the signal's record while there is one, else the method | immutable read |

`exceptionOuter` stays and moves to `Exception >> primOuter`, which `outer` sends for a resumable
exception.

`mt-process` gains `Marker::Restart`, `Marker::DefaultAction`, `Pending::Restart` and what the frames of a
signal say in `HandlerSearch`, `HandlerRun` and that marker (section B). The object header, the bytecode
(version 2), the image format and the runtime layout do not change through this decision.

## Stages

| Stage | Builds | Files | Needs |
|---|---|---|---|
| R2 | A to E, without step 3 of E | `mt-process` `frame.rs`, `lib.rs`; `mt-interp` `unwind.rs`, `send.rs`, `primitives/exceptions.rs`, `primitives/mod.rs`; `corpus/Kernel-Exceptions`, `PRIMITIVES.md` | the walk of C |
| R3a | F.1 without blocks, F.4, F.5, F.6, F.7 | `mt-interp` `transactions.rs`, `unwind.rs`, `primitives/exceptions.rs`; `mt-tx` | the walk of C |
| R3b | F.2 | `mt-tx/src/transfer.rs`, `mt-interp/src/unwind.rs` | R2, R3a |

R2, R3a and R3b are built.

**Required tests.** Each new one is run under both executors, with the JIT on and off.

| Stage | F-34.3- | Remark |
|---|---|---|
| R2 | 628 to 640, 642 to 647 | 633, 634 and 647 are shown in part today; of 646 the half on offers is ADR-041's; 644 with no worker free and with helping |
| R2, with the floor | 667, 674, 677 | |
| R3a | 668 to 671 | |
| R3a | 648, 649, 651 to 661, 683 | with F.4 for restarts; 655 to 657 order the invalidation with checkpoints |
| R3b | 393, 394, 396, 397 | rebuilt blocks |
| R3b | 689 | a path this implementation does not have; `ConformanceTransferExhaustionTest` shows question 4's two things by fault injection |
| ADR-041 | 641, 650 | need an offer |

The other rows between F-34.3-662 and F-34.3-688 are the handler floor's (662 to 666, 672, 673, 675,
676, 678 to 682, 688) and ADR-041's (684 to 687).

Tests that assert the old rules are turned round: `TransactionTest`
(`…AHandlersReturnBelowTheBoundaryCommits`, `…RetryBelowTheBoundaryCommits`,
`…OuterAndPassFromBelowTheBoundaryAreRefused`) and `NestedTransactionTest`
(`…TransfersOutOfALayerMergeIt`, `…OuterAndPassBelowALayerAreRefusedInsideIt`) in R3a.

## Implementation notes (stage R2)

Built: A to E, without step 3 of E. What the sections above leave open:

- **The standard restart is chosen in the same primitive.** The corpus tells it whether the name is
  `#resume` and the exception `isResumable`; the runtime adds that it is no reconstruction, and the
  transfer is `Pending::Resume` to the signal's frame. `exceptionRestarts` answers the runtime's half
  as its first element.
- **Every search for a signal's frame is `signal_of`**: `resume:`, `primAnswer:`, the inspection and the
  invocation; that of `resignalAs:` since 2026-12-27 `signal_handled` (section B). `return:`, `retry`, `retryUsing:`, `pass` and `outer` look up the
  active handler (`find_handler`), as before, and `resignalAs:` does so first: without a running
  handler it goes nowhere, although the signal may be active (§5.5.5). `Pending::Resume` names that
  frame (`signal`, in place of `run`), which may be the activation of a default action.
- **`outer` of a reconstruction is a `pass`**, whatever its class answers for `isResumable`: the
  runtime decides it in `exceptionOuter`.
- **The arguments are read at the point of call**, into an Array of the runtime in the process's home
  region. A cleanup on the way that changes the Array a program gave changes nothing, and a selected
  allocation lease does not receive it.
- **What a default action's value means after a crossing** (F.6, with question 1). The reconstruction
  is signalled anew, at the entry of the transaction, and it is not resumable. When no handler takes
  it, its default action runs there. *Amended for 0.11.0* (§18.2, the administrator, 2026-12-26): its value
  is nobody's. It is discarded, and the expression of the outermost transaction signals a
  `TransactionFailure` with the reconstruction as its cause (ADR-019 L.1), after `outer` as after `pass`, and
  whether or not the signal that was passed still lives. The failure is a new signal in the block of the
  forwarding handler, so a handler that this one has set up around the transaction is asked.

  Up to 0.10.0 the value depended on which signal had crossed (§18.5, "The offer point of a forwarded
  exception"). `outer` of a resumable exception raised one in the transaction, which ended with it, and the
  transaction's expression had the value. `pass` raised none, so the signal that it passed had it, or, where
  that had ended meanwhile, `CannotReturn` was signalled at the transaction's entry. For the offer point the
  difference remains.

  So `pass` travels with the crossing (`Pending::Forward`, `NativeKind::Forwarded`), through every
  scope that the exception leaves. An `outer` or a `pass` that a later handler sends to the
  reconstruction is a `pass`, by the rule above: nothing can resume it.
- **A `Warning` or `Notification` that a handler of a transaction forwards from inside a closed child**
  crosses the transaction too when no further handler of the transaction takes it (§18.1): its
  reconstruction is a forwarded exception, not one signalled in the transaction for the first time.
  That holds wherever in the transaction the handler was established. A handler around the child has
  entered it, and `NativeKind::Forwarded` below the reconstruction's signal names its frame. A handler
  within the child goes with it; ADR-019 L.1, as amended, has the test for that one.
- **Which searches `NativeKind::Forwarded` directs.** Those that go on with the signal that delivers the
  reconstruction: that signal's own, and that of a `pass` of it by a handler which the exception's class
  establishes in its own method `signal`. Otherwise such a class would let a handler be asked that the
  forwarding one established around the transaction (§18.5), and only behind a transaction. A second
  `signal` begins at its own signal point (`Process::goes_on_with`).
- **`isResumable` answers false for a reconstruction** (§5.5.5, §18.3), so that a handler that asks it
  need not try `resume:`, and whatever the exception's class says (section B). `resume:` and `resignalAs:` ask the runtime first, as before, and so say where the exception was
  reconstructed: `TransactionBoundaryError` or `ProtectedSemanticsError`.
- **A running default action is recognised by its marker** where the return of an allocation lease asks
  what still uses its storage (§4.21.9; `allocation_lease_in_use`), no longer by the primitive of its
  method.
- **Question 7's test** is `ConformanceRestartTest >>
  testWhichHandlersASignalOfAHandlerBlockReaches`, turned round for 0.11.0.

## Implementation notes (stage R3a, for restarts)

Built: F.1, F.4 and F.5 for `Pending::Restart`; ADR-019's amendment of slice NF1 has the
same for completions, whose machinery this is.

- **`Pending::Restart` abandons what it leaves** (`Pending::abandons`, `Pending::target`). At a boundary
  it is any other transfer of a choice: a layer is discarded, and an attempt is validated before it is
  rolled back (`Interpreter::abort_transfer`), so an invalid one retries and the choice goes with it.
- **The arguments are extracted in one call of the hook** (`Interpreter::extract_arguments`), so that
  what two of them hold arrives as one object. The Array that carries them to the restart's block is
  made after that, in the domain that receives the copies: outside the attempt, or in the chunks of
  the scope that goes on. Sent inside an attempt it would otherwise be the attempt's, and discarded
  with it. Its stores are bookkeeping (ADR-019 C.11), since nothing but the transfer names it.
- **`invokeRestart: #resume`** of a signal outside is the completion that `resume:` is, with its
  extraction.
- **Nothing is allocated for the transfer after the send** (F.3), so the Array and the copies are the
  capacity that §18.5 speaks of.

## Consequences

- A handler can choose a recovery that lies between the signal and itself. Code that establishes
  none pays nothing.
- A program sees three changes besides the new messages: `pass` of an exception that nobody else
  handles no longer returns to the passing handler where the exception is non-resumable; a
  completion that leaves a transaction loses the transaction's writes, without an error; a value
  that such a completion carries can be refused.
- `resignalAs:` from inside a transaction the handler entered carries a block that holds the
  replacement. A replacement that the transaction allocated is refused with
  `TransactionBoundaryError`: it is a discarded identity object like any other.
- An extraction whose transfer is replaced leaves garbage, nothing else.
- No code of the corpus outside the tests relies on `pass` or `outer` of a non-resumable exception
  returning. The sources send them at four places: `HttpRequestHandler >> serve:` (twice) and
  `McpStdio class >> browserToolsOn:token:writer:fallBack:` pass a `NetError`, and
  `TestCase >> unwrapScopeFailure:` (since D245 `TestEnding >> tell:after:`) passes a `ScopeFailure` as its last statement. Neither class has
  a default action that returns, so no statement after a `pass` runs today; if one did, the first
  two would answer on a broken connection, which the new rule excludes. `outer` is sent by
  `Exception >> pass` alone.
- A search and an inspection walk the frames, as handler search does today. Their cost grows with
  the depth of the stack between the signal and the handler or restart.

## Questions on the text, and how they were settled

The readings below are what is built. The administrator approved the wording for 1 to 3, 5, 6 and 8 on
2026-12-25, and the text says it now. The seventh was decided on 2026-12-26, for 0.11.

1. **§5.5.5, a default action that returns after a non-resumable exception was forwarded.** The text
   gives the `outer` expression that value "for a resumable exception" and is silent on the other
   case. ANSI, read in the public draft, revision 1.9 of December 1997: `outer` on a non-resumable
   exception "will not return" and "is equivalent to #pass"; `pass` without an enclosing handler
   runs the default action "as if no handler had been found when the exception was originally
   signaled"; and for a non-resumable signal "the action taken upon completion of the #defaultAction
   method is implementation defined". *Settled:* the value goes to the signal expression, as it does
   today where nobody handled the signal, and the forwarding handler does not continue. Proposed
   wording: "For `pass`, and for `outer` on a non-resumable exception, the signal expression has
   that value, as where no handler accepted the signal, and the forwarding handler does not
   continue."
2. **§5.5.6, is a signal active during its default action?** ANSI calls a completion there
   erroneous. *Settled:* yes, as section B says, since §5.5.5 lets the duration of a signal end when
   its expression returns or is unwound. `return:` and `retry` need a handler and signal
   `CannotReturn` there.
3. **§18.5, a local restart of the aborted scope, named through the reconstruction.** §18.5 promises
   `TransactionBoundaryError` for a name "that its lapsed offer lists"; F-34.3-650 speaks of "an
   aborted scope's restart". A local restart is described nowhere outside its scope (F-34.3-690).
   *Settled:* listed names only; for any other name `RestartSelectionError`.
4. **F-34.3-689, a reconstruction that fails after the rollback.** By F.3 the event does not occur,
   and §34.3 requires an internal event "only of an implementation whose own execution produces that
   event". *Settled:* the row is recorded as a path that this implementation does not have, after
   R3b has shown two things by fault injection: every shortage of an extraction is reported at the
   point of call with nothing unwound; and the transfer completes when every allocation between the
   first rollback and the start of the restart's block would fail. Both are shown (F.3). *Under
   `--low-latency`* the second one was shown for the global way of an allocation alone until 2026-12-26:
   the local way did not ask the hook, so that the check could notice nothing there. An allocation
   through `Interpreter::alloc` asks once now, whichever way it takes (`Interpreter::injected_shortage`).
   In every mode two kinds do not ask, so the check says nothing of them: Floats and large Integers,
   which `mt-values` allocates, and what `Interpreter::alloc_rooted` makes (messages, `Process`
   objects, futures, leases).
5. **§18.5, the receiver of a block that does not use it.** "The receiver that the block had,
   extracted as an argument is." *Settled:* only a receiver that the block or a nested block uses is
   captured (§6.8.3), so that a block without `self` is not refused for the object whose method
   created it. F.2 says what reflection shows.
6. **§18.5, a value from inside that embeds a block from outside.** The text forbids an embedded
   block of an abandoned scope and is silent on one from outside. *Settled:* it is a surviving
   reference and keeps its identity (§19.4).
7. **Which handlers a signal raised in a handler block reaches.** ANSI evaluates a handler block in
   the exception environment of its `on:do:`. From the code, not yet from a run, the search also
   asks the handlers between the first signal point and that `on:do:`, which the first search has
   passed. The text does not decide it. *Settled for 0.10.0:* unchanged. R2 pins today's behaviour
   with a test whose comment says that it is no rule of the text. *Settled for 0.11.0* by the
   administrator (2026-12-26): the ANSI rule, §5.5.5; section C has it.
8. **§18.5, the receiver of a carried block that is itself a block of the scope.** The table has the
   receiver "extracted as an argument is", and the second rule below it counts a receiver that is a
   block with what can be exported; the last rule names only "the blocks that its bindings hold".
   *Settled:* it is rebuilt.
