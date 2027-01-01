# ADR-041: Restart offers — one offer point in three steps, answer plans as marked activations, live offers in a table of the ledger

Status: **Accepted** (2026-12-24)
Date: 2026-12-24
Spec: §19.12 (all of it), §11.9.8, §5.5.2, §8.4, §8.11.2, §18.2, §18.5, §19.11.2, §27.6.4, §4.18.4,
§4.20.2, §4.20.4; Companion §1.1; the required tests F-34.3-641, F-34.3-650, F-34.3-684 to
F-34.3-687 and F-34.3-690 to F-34.3-752, and the rows named under Stages. Rests on ADR-040 (the
restart stack, the signal of an exception, restart transfers). Amends, with the code: ADR-011 (D,
failure descriptions, endpoints), ADR-013 (the plan value), ADR-016 (schemas), ADR-018 (E, join and
exit; the records), ADR-019 L (export), ADR-020 (closed children).

This record settles the building stages R4 to R7 far enough that each can be cut as a slice of its
own. Function names of the runtime are proposals; the order of the steps, the owners of the state
and the lock order are not.

## Context

**What is new.** ADR-040 gives a handler the choice among restarts of its own process and
transaction. At a process or abort boundary that choice ends today: the child or the transaction
has gone when the outside handler runs. §19.12 lets the choice cross as data, in three forms:

| Form | Who decides | When |
|---|---|---|
| Answer plan | Data supplied with the operation | At the signal point, without running any code of the supplier |
| Live offer | A handler of the supervising process | While the child waits at its signal point |
| Lapsed offer | The receiver of the failure | Afterwards, by executing again under a plan |

**What the runtime has today** (0.9.2) that this can use:

- An unhandled exception ends in one primitive, `unhandledException` (`Interpreter::unhandled`),
  which the default action reaches. It reports to the host and begins
  `Pending::Terminate(Termination::Unhandled(exception))`.
- An exception that finds no handler in a transaction is intercepted at the abort boundary before
  anything unwinds (`abort_boundary_crossing`).
- One encoder builds every `FailureDescription` from raw slots under the class's escape schema
  (`mt-facilities/src/failure.rs`), with limits and marks for what it cut.
- One optional argument, `under:`, carries the plan of an operation that creates children
  (ADR-013).
- Children, scopes and endpoints have records in slabs of the ledger, each with a cancellation word
  or a state under a lock.

## Decision

### A. The offer point

One function of the interpreter, `offer_point`, runs the steps of §19.12.4: the plan, the live
offer, the lapse. It is called for the first three rows. The last two name plans that the search asks:

| Governed block | Called | Steps |
|---|---|---|
| Body of a process | In `Interpreter::unhandled`, before the report to the host and before the unwinding | Plan, live offer, lapse |
| The same, for an `Error` in the body of a task scope | Where the search meets the scope's boundary, before the unwinding and before the children are cancelled | Plan, live offer |
| Transaction, layer, closed child | Where the search meets the abort boundary, before the in-scope unwinding | Plan, lapse |
| Flattened `atomic:` with a plan | Where the search meets the plan's activation (section E) | Plan |
| Body of a task scope with a plan | The same; for a `Warning` or a `Notification` in `Interpreter::unhandled`, before the first row | Plan |

- **In a process body the default action has run first.** A signal reaches the offer point if it
  "would otherwise end a process body as a failure". Only the default action knows that: a
  `Warning`, a `Notification` and a plain `Exception` answer from it, and an application may
  override it. So the offer point is where the default action gives up (question 2). At an abort
  boundary no default action runs, today as before.
- **What stays inside a transaction reaches no offer point there**: a `Warning` or `Notification` that
  `signal` signals, for the first time or again (`stays_inside_attempt`, §18.1). The same test decides
  at a flattened block (question 4).
- **Which signal.** The offer point is that of `signal_of(e)` (ADR-040 B). The block has one only if
  that signal's frame lies above the block's base. A `pass` from inside of a signal raised outside
  therefore has none, and an `outer` has one (§18.5, F-34.3-400 to F-34.3-403). The base is the
  abort boundary, the plan's activation, or the bottom of the stack.
- **An `Error` that is about to end the body of a task scope** has the offer point that it would have if
  it ended the process (§10.8, decided on 2026-12-25). The body is no governed block of its own: the
  plan and the channel are the process's, and offered is what the signal sees in the process. A restart
  around the scope is among that. Choosing it leaves the scope as every transfer does, and the children
  settle first.
  - *Where:* the search ends at `Marker::ScopeBoundary` (ADR-018 E.6) and asks there. No default action
    runs, before the offer or after it. An exception that is no `Error` passes the boundary and has the
    offer point of the first row, and no second one.
  - *When:* nothing has unwound and no child is cancelled while the offer waits. A child that fails
    meanwhile ends the scope, not the wait. Whoever supervises is asked before a handler around the scope
    is, for that one takes the `ScopeFailure`.
  - *Afterwards:* the end of the wait finds the frame of the search on top, where it finds the activation
    of the default action at the end of a process (`Interpreter::end_signal`). The body fails and nothing
    is reported as unhandled. The `ScopeFailure` is another signal with its own offer point, and so is that
    of every scope around, and an error of a cleanup block on the way.
  - *The offer that lapses* stays with the failure of the body, the cause of the `ScopeFailure` (H.4).
- An applied entry or an accepted answer makes no unhandled report. A lapse goes on as today.

### B. The offered restarts

One walk computes them for every use: the plan, the description and through it the check of an answer.

1. From the signal's frame, innermost first, over the live `Marker::Restart` frames (ADR-040 C).
2. The first frame of each name stands for the name; later ones are dropped.
3. Of those, the ones with a declaration whose frame lies above the block's base are offered.

A description lists at most 32; the outermost are cut and it says so. The limit is the description's
alone (question 5):

- **A plan finds every offered restart.** It names one without having seen a description, so where a
  plan governs the block the walk goes on to the block's base. Without one it ends with the first
  restart that is cut.
- **Whoever chooses from the description chooses among those it lists**: the supervising process, whose
  answer with another name is `InvalidAnswer`, and `planChoosing:`.

> **The binding needs no state.** Between the offer point and the answer nothing unwinds. An answer
> is stored as the number of the entry in the list, and the same walk finds the same establishment.

In a cleanup block during an exit, the walk ends or jumps as ADR-040 C says, so only the restarts of
the cleanup block are offered (§18.4, §8.3).

### C. The standard restart

`#resume` is offered when the signal can be resumed and the escape schema of the exception's class
declares a resumption kind. The runtime may send nothing here (§19.12.3), and need not: the class has
answered `isResumable` as the signal began, and the frame of the signal has the answer (ADR-040 B).

| The signal | `#resume` |
|---|---|
| Can be resumed | Offered with a resumption kind; else hidden (F-34.3-695) |
| Cannot | There is none; an application's `#resume` is a restart like others |
| Is that of a reconstruction | There is none |

**Of the kernel's classes `ZeroDivide` alone declares a kind, `#scalar`** (D244; *in 0.11.0 and before, none
did*). The kind takes a number of every representation, a character, `nil`, `true` and `false`; text and references
do not fit, and no kind for numbers alone is added, so that §19.12.2 stands as it is. `MessageNotUnderstood`
can be resumed too and declares none: it is nearly always a mistake in the program. A `Warning` or a
`Notification` goes on by its default action, before an offer point. What follows for `ZeroDivide`:

- Its offers list `#resume` first, and there is one wherever nobody handles a division by zero, also
  where the program has established no restart.
- A supervised child waits at the division, where it failed before. So its creator has to wait on it: a
  loop over `isPending` asks nobody, and neither does the wait of another process.
- An entry of a plan that chooses `#resume` for every exception applies to it.

The class comment of `Exception` says how a class gets `#resume` offered: a resumption kind in its
schema, and an `isResumable` that answers true. An answer to `#resume` is `resume: value` (ADR-040 B).

### D. Declarations

```smalltalk
aBlock withRestart: aName offering: aDeclaration do: restartBlock
aBlock withRestart: aName offering: aDeclaration report: aText do: restartBlock
```

They are keyword messages over ordinary objects, with no new syntax (D6). A declaration is an Array
of Associations from a parameter's name to its kind, as in §19.12.2:
`{ #replacement -> #completedValue }`. `#()` declares a restart without parameters.

| Kind | Accepts |
|---|---|
| `#scalar`, `#immutableText`, `#immutableBytes`, `#completedValue` | As in an escape schema (ADR-016) |
| `#admissibleReference` | A reference that may be passed to the offering process as a child's capture may (§7) |
| `{ #optional. aKind }` | `nil`, or an instance of the kind |
| `{ #boundedSequence. aKind. n }` | A completed sequence of at most *n* elements of the kind |

`#optional` and `#boundedSequence` alone mean "of any kind above but a reference" and the encoder's
limit. The primitive `restartDeclaration` checks the Array, copies it into an array literal of pairs
(`#(#(replacement completedValue))`, a compound kind being a literal too), and refuses anything else
with `InvalidArgument` before the protected block runs. The copy is a value (ADR-042): it passes
every boundary as itself, and `RestartDescription`s with the same declaration are equal. An answer is
never cut to fit: a sequence that is too long does not satisfy the declaration.

The activation that establishes the restart holds the copy in the slot where a local one has `nil`,
and `parameters` of its description answers it. A shortage in the copy is `ResourceExhausted` at the
send, and the protected block does not run. The fault operation `#restartDeclare` of the
fault-injection build fails any one of its array literals.

`mt-interp/src/declarations.rs` holds the check and the comparison of arguments with it, for the
plans, the live offers and the resumption kind of a schema alike. What the table leaves open:

- **Two questions.** The comparison is of representations and asks no authority. A reference is an
  object with identity, and a completed value is one whatever it embeds. Whether an argument, or what
  it embeds, may be passed to the offering process is for the boundary engine, and an answer needs
  both (§19.12.5): the wrong kind is `InvalidAnswer`, a reference that may not cross
  `BoundaryViolation`.
- **`nil` is a scalar**, as `true` and `false` are and as in an escape schema. It is no text, no byte
  sequence and no reference: for these a declaration says `#optional`. An escape schema takes `nil`
  for a field that is unset, which an argument cannot be.
- **A completed sequence** is an array literal or a read-only Array (`asReadOnlyCopy`). The second may
  hold references, and values that no literal holds. A String is text, not a sequence.
- **Refused, too:** a kind nested more than eight deep, two parameters with one name, a negative bound.
  A bound of 0 admits the empty sequence.
- **A handler of the process** may choose the restart with any arguments: §5.5.4 compares those with
  the block's arity alone.

A restart's report text is kept whole for `restarts`. A description cuts it at the encoder's text
limit and marks that.

### E. An answer plan governs through a marked activation

A plan "acts as an outermost handler of its block that runs no application code" (§19.12.6). So it
is found where a handler is found: in a marked activation.

```smalltalk
privateGovernedBy: aPlan [
	| counts |
	<primitive: #planMarker>
	^ self value
]
```

`planMarker` never succeeds. It stamps the activation with `Marker::Governed { body: false }`. The
plan is the argument, `counts` an Array of small integers, one for each entry, made on entry in the
process's default allocation domain.

Any method may name the primitive, so the reader asks for both (amended 2026-12-27;
`Interpreter::governing_plan`): an activation governs only with a plan that the runtime made as its first
argument, and with an Array that its process can write, with a small integer for each entry, in the first
temporary after the arguments. Any other one is passed over, as before its block begins.

- **The counts live and die with the activation.** A retry, a rollback and a second evaluation
  begin with new ones (§16.2, F-34.3-711, F-34.3-723). Neither checkpoint changes. The array exists
  before it is needed, so applying an entry allocates nothing for it.
- **A count is raised by an ordinary, logged store.** The plan's activation can lie outside a
  stretch that is executed speculatively, and the array with it. The store goes the way of every
  write to an object, so that a Level 0 recovery restores the count (§19.12.6). This is a precaution
  that no test can show today: Level 0 ends such a stretch before a signal (ADR-022 E.1, row 9), and
  every transaction or layer in which an entry applies is one that the plan's activation began in.
- **A plan does not end with an exit.** The live-frames walk skips handlers and restarts of an
  execution that is exiting. It must not skip plans: in a cleanup block an applicable entry is still
  applied (§8.4, §19.12.7, F-34.3-687). The walk therefore yields a `Governed` activation from an
  ended range too, and what can be chosen there is limited by section B alone.
- **After a plan that did not apply the walk begins at a live frame again.** It knows an exit by the
  frame of its cleanup, which lies above the plan's activation. Begun below that activation, it would
  find the ended handlers of the scope live, and one that took a cleanup block's signal would let the
  transaction commit (§18.4). So the search begins each time at the handler it asked last, and passes
  over what is not below the plan. A debug build asserts where a walk begins
  (`Process::frames_below`).
- **`body: true`** marks the activation around a process body. The search passes over it, because
  the default action comes first (section A), and `unhandled` consults it. Every other one is
  consulted by the search.
- **Whose plan an activation carries** its place tells. That of a scope or of a closed child lies
  directly above the abort boundary, with at most the block of the form below between them, and
  `offer_point` asks it once the exception has been intercepted (§18.2). One further up belongs to a
  flattened `atomic:`: the search asks it where it comes to it, and goes on below it when no entry
  applies.
- **Forwarding from inside** (ADR-040 F.6) skips the handlers between the forwarding handler and the
  boundary, but no plan. `outer` signals where it stands and searches below the handler, so the
  search first asks the plans of the flattened blocks between, up to the first abort boundary; the
  same holds for the reconstruction that goes on below that handler after a crossing.
- **After `pass` the place of the signal that it forwards decides** (§18.5, §19.12.4): the plan of a
  block is asked for a signal raised in that block, and `pass` raises none. Out of a child it leaves a
  reconstruction, whose signal point is the entry of the child. For it the plan of a block around the
  child is asked if the exception was signalled in that block, with the restarts visible at that point,
  and not if the handler has entered the block. A closed child that the handler has entered has no offer
  point after `pass` either: it asks no plan, and the failure carries no offer, whether `pass` left it
  straight or out of a child in it. It has one for a signal that was raised in it all the same: the
  handler signals a `Warning` again there, nobody in the child takes it, and its default action sends
  `pass`. `Process::signal_passed_by` finds the frame of the signal in both places. It also finds one that
  has ended while its handler goes on (§10.8). Out of a child the plan is asked for that one too: the text
  asks where the signal was raised, and the restarts are those of the reconstruction (*0.11.0; before, the plan
  was not asked*). A signal that leaves the block itself is asked for only while it lasts. Where the exception
  is itself the reconstruction of one that another handler passed out of a transaction, it is the signal
  forwarded there: two handlers that pass raise as little as one.
- **The body of a task scope** (`TaskScope run:answering:`, decided on 2026-12-25). `governed:by:` wraps the
  block, as that of `Transaction` does, so there is no new frame and no new marker. Its place tells the
  plan of such a body: two activations above `Marker::ScopeBoundary` (`governs_scope_body`). The search
  asks it like that of a flattened block, on its way out of the body. Two rules differ:
  - *A `Warning` or a `Notification`* passes the plan. A handler outside the scope may take it, and its
    default action may go on. Where that would end the process, `unhandled` asks the plans of all scopes
    around the signal, from the inside outwards, and then goes to the process's offer point
    (`ask_scopes_below`).
  - *An `Error`* ends its search at the innermost scope. The plans of the scopes around that one are asked
    there by the same function, before the process's own plan and its channel. Each chooses among the
    restarts above its activation, those of the inner bodies included. For any other exception the search
    goes on, so a handler between two scopes comes before the plan of the outer one.
  - *In a cleanup block of the failing body* the plan is found although the exit has begun, as in a
    transaction, and only the restarts of the cleanup block are live. The exit goes on after the block.
  - *A child* has a stack of its own and does not see the plan. The failure that `join` signals is a signal
    of the body.
- **What is not covered:** a signal raised in a child, by that second `signal`, ends with the child. The
  plan of a further block around the child, which the handler has entered as well, is then not asked for
  the reconstruction, although the signal was raised in that block too. It would take a record in
  `NativeKind::Forwarded`.

| Operation | Becomes |
|---|---|
| `Transaction atomic: b answering: p`, no transaction open | `self atomic: [ b privateGovernedBy: p ]` |
| the same, inside a transaction | `b privateGovernedBy: p` |
| `Transaction atomicNested: b answering: p` | `self atomicNested: [ b privateGovernedBy: p ]` |
| A child with a plan | It begins in a kernel method on its safe callable, marked `body: true`, or `body: false` for a closed child, whose base is an abort boundary: `privateGovernedBy: aPlan` and `privateGovernedBy:with:` for the body of a future, a task or a fork, `privateGovernedBy: aPlan callback: …` with up to three arguments for a callback, which arrives at `#callbackStarted` first |

The first two rows are one form: `atomic:` evaluates its block in place inside a transaction, so
`self atomic: [ b privateGovernedBy: p ]` is both. A child's entry takes the plan before the arguments of
the block, so nothing is allocated between acceptance and start. It is the child's lowest activation,
and the logical stack does not show it (§28.1), as it does not show the entry of a callback.

**Rejected: a field of the process.** A process can be governed by several plans at once, one for
each nested block, and each belongs to an extent. It would be the vector that ADR-040 A rejected.

### F. The plan object

`AnswerPlan` is a read-only object of the runtime (tag VALUE), made by the primitive
`answerPlanMake` and by nothing else. It holds rows: kind of selector, selector, restart name,
read-only Array of arguments, bound.

```smalltalk
AnswerPlan on: ParseError choose: #skip with: { }
AnswerPlan on: UnexpectedToken, InvalidNumber choose: #skip with: { } times: 3
AnswerPlan onExactly: ParseError choose: #skip with: { }
AnswerPlan onTagOf: ParseError choose: #skip with: { }
AnswerPlan onEveryExceptionChoose: #skip with: { }
aPlan , anotherPlan
```

- **Construction** refuses, with `InvalidArgument`, a selector that is no exception class or set of
  them, a tag of a class without an established schema, a name that is no Symbol, and a bound that
  is no integer of at least 1. A set is read once and not kept. The row has the interned Symbols of
  the kind and the name, and the name and the bound must be completed (amended 2026-12-27). `entries` answers the rows as
  `AnswerPlanEntry` values for inspection.
- **What the forms leave open.** Every form takes `times:`. A bound is any positive Integer, kept as
  it is given: §19.12.6 names no largest one. The class decides, so `2.0` and a fraction with
  denominator 1 are refused. A set is an instance of `ExceptionSet` itself, with the sets in it
  flattened. One of a subclass is refused, because its `handles:` would be code of the application,
  and so is an empty one. The objects of a plan lie in the process's own region, whatever allocation
  domain is selected (ADR-018 C.2).
- **`,`** joins two plans into one, and a plan with a request into a `CapturePlan`, in either order
  (section G).
- **An imitation is no plan.** A program can make an object of the class, but not one with the tag
  VALUE. Whoever uses a plan asks `mt_interp::answer_plans::rows`, which looks at both.
- **Matching** follows the superclass slots of the class objects from the exact class of the
  exception. It sends nothing (F-34.3-720). A change of the hierarchy between two offer points is
  seen; inside a transaction the code epoch covers it, as it covers method lookup (§28.3).
- **Applying.** The first entry whose selector matches, whose name is in the list of section B,
  whose arguments satisfy the declaration and are admissible for the offering process, and whose
  count is below its bound. Its count is raised and `Pending::Restart` begins (ADR-040 E), or
  `resume:` for the standard restart. The arguments are immediates, completed values and admissible
  references; none has an identity that a copy would have to renew, so they are handed over as they
  are (§1.1).
- **Passage.** The boundary walk needs no rule for the class (ADR-011 D.2): a plan is read-only, so
  the walk descends into it, judges each argument for the recipient, and lets classes and schemas
  pass. An `OfferDescription` passes everywhere by the same rule, because the runtime puts nothing
  into it that a recipient could not have. `LiveOffer` is in the table of the owner-bound classes. An
  object that a program made with one of the first two classes has the tag of its owner and is judged
  as the owner's. So a plan with a process-owned argument can be built, and is refused where it is
  passed (F-34.3-709). At a transaction, which it does not cross to reach, its entry does not apply.
- `planChoosing:` and `planChoosing:with:` of a lapsed offer make a plan of one entry: the tag of
  the summary's class where it has a schema, else the exact class. They refuse a name the offer
  does not list and arguments that do not fit, with `InvalidArgument`: deriving a plan is
  constructing one, and nothing has been chosen yet. The runtime compares the arguments with the
  declaration in the offer's row, by the function that the offer point uses.

*A plan that did not answer* (slice WS-SQ, 2027-01-01). §19.12.6 makes no error of an entry that does not
apply, and there can be a good reason for it, so nothing warns. But the failure of a parallel collection or
reduction, whose record keeps the plan, says in its text why the first entry that selects the exception of its
first failed child did not answer: the restart was not on offer, the number of arguments, the kind of one, or
the bound was reached (`answer_plans::why_unanswered`, from the description's lapsed offer alone). A future, a
task and a fork keep no plan, and deliver the error itself; a `FailureDescription` therefore prints the
restarts that were on offer, but for `#resume`.

### G. How an operation takes a plan or a channel

ADR-013 gives each operation one optional argument, `under:`. It stays the one: `CapturePlan` gains
two facets, `answering` (an `AnswerPlan` or `nil`) and `supervised` (a Boolean), both part of its
equality: they stand before the requests in the chain that is its `requestKey` (ADR-018 B.1), which
stays `nil` exactly for a plan of snapshot names, so that such a plan costs an operation one read of a
field, as before. An `AnswerPlan` answers `asCapturePlan`, so plans compose with `,` as before:

```smalltalk
items parallelCollect: aBlock under: (BorrowRequest exclusiveEach: ranges) , plan
```

| Short form | Means |
|---|---|
| `parallelCollect:answering:` and the same for `parallelDo:`, `parallelCollectTransfer:`, the reductions | `… under: plan asCapturePlan` |
| `futureAnswering:`, `Task execute:answering:`, `scope fork:answering:` | the same |
| `futureSupervised`, `Task executeSupervised:`, `scope forkSupervised:`, `parallelCollectSupervised:` | `… under: CapturePlan supervised` |

- Safe callables and generators refuse both facets with `InvalidCapture`. An actor request takes
  neither in 0.10.0.
- The short forms take an `AnswerPlan` and nothing else: `InvalidArgument` for `nil`, for a
  `CapturePlan` and for an imitation. `under:` takes an answer plan as it takes a request.
- Where a child finds its plan: a future, a task and a fork begin in the operation itself, which has the
  plan as its argument. An invocation begins later, on any worker, and reads it from the operation's
  record in the ledger, whose field `plan` is set for an answer plan as it is for a request.
- Both facets are checked in the boundary setup, before acceptance: the plan's arguments for the
  children, also over an empty collection (F-34.3-339, F-34.3-409); a channel inside a transaction
  with `TransactionEffectError` (F-34.3-750). Where an operation is forbidden inside a transaction,
  that comes first (§11.9.8).
- A transaction-compatible collection reads the plan where it reads its other facets: in the
  parent's setup.

### H. Descriptions, summaries, lapsed offers

**H.1 `OfferDescription`** is a read-only object of the runtime (tag VALUE) that passes every
boundary. Its slots: the identity (a fresh object that nothing else holds), the summary, the rows of
the restarts (name, text, declaration, whether standard), the origin (process identity, logical
position or `nil`), the disposition (`nil` while pending, `#unanswered`, `#declined`, `#abandoned`),
whether it lapsed at an abort boundary, and whether something was cut.

A pending offer and the lapsed offer it becomes are two objects with one identity object, because a
description is immutable and others may hold the first. `isSameOfferAs:` compares it.

`answer:` and its kin, sent to a description, signal `TransactionBoundaryError` where it lapsed at
an abort boundary and `OfferStateError` otherwise. For an offer that is still pending, the message
text says that a description cannot be answered and the live offer can (question 7).

An imitation describes no offer. A program can make an object of the class with `basicNew` and fill it
by reflection, but not one with the tag VALUE (§28.2). It prints as any object. `answer:` and its kin,
`restarts`, `includes:` and `planChoosing:` signal `OfferStateError` for it, whatever it holds. In an
exception's slot it counts as no offer: `invokeRestart:` signals what it signals without one.

**H.2 The summary** is a `FailureDescription` made by the encoder for the recipient of the failure,
with the boundary engine in a mode of its own, `Mode::Summary`: whatever the recipient may have,
the engine admits only what gives no access. The recipient stays, because at an abort boundary it
says which allocations are discarded. The summary is never reconstructable. It always carries the
exact class.

| Met in a field | In the summary |
|---|---|
| Scalars, texts, bytes; completed values, walked | Included |
| A process identity; a descriptor of a region, of a registered footprint of any kind or of a transfer unit; a class | Included, if it exists outside the scope being left |
| A shared reference, an actor reference, a future, a task, a safe callable, a cancellation capability, a transfer receiver; every owner-bound or process-owned object | Not admissible |
| A borrow request, an allocation request, a value that holds one, such as a `CapturePlan` with requests; a transfer-result descriptor | Not admissible: the text includes no other object of §4.11.2. Such an object describes an operation somebody intended (§4.18.2) |
| The descriptor of a temporary footprint | Not admissible, see below |

The engine walks a read-only object as it walks a value: what the object holds decides. So a
transfer unit's descriptor, which holds its region's descriptor and a number, is included. So is a
`CapturePlan` that only names cells: the text does not mention plans.

A request is known by its class. It may hold no reference at all, as `AllocationRequest private` does,
or be made in the scope that ends, so the engine asks before anything else. It also looks into values
without references, which pass everywhere else unseen (ADR-016 §2), at each part once.

The descriptor of a range, of a subregion, of a union and of a shared storage's footprint is included like
any other, `==` to the original. It names what it covers in a slot that no recipient reads (ADR-018's
amendment on what a footprint's descriptor holds). Until that amendment it held the objects or a
reference in its named slots, and a summary left it out. A temporary footprint stays behind: its descriptor
is bound to its lease (§4.23.6) and still holds the object.

For a field that is not admissible the schema decides:

```smalltalk
#escape : {
	#tag : #InsufficientFunds,
	#resumption : #scalar,
	#fields : { #ledger : #survivingReference, #owner : #survivingReference },
	#summary : { #ledger : #absent, #owner : #typeTag }
}
```

`#absent` and `#typeTag` put the alternative in place and name the field in `withheld`. An
`#optional` field has `#absent` without saying so. A field without an alternative makes the
**fallback summary**: class, tag where there is one, class name, message text, reason, no field. So
does a class without a schema, and an encoding that passes its limits. `reason` says which:
`#withheldField`, `#noSchema`, `#tooLarge`. The offer is made all the same.

The summary has no causes and no retained failures of children: those are the description's own. It is
marked as truncated where the description has any.

**H.3 How an offer travels to the failure.** `Termination::Unhandled` becomes
`{ exception, offer }`; `NativeKind` keeps its 48 bytes. The offer is `nil`, the rows taken at the
offer point before any frame goes, a description that was already posted, or a mark that it was
omitted. The rows are made only when a restart is offered. The encoder makes the summary, and it and
the delivered failure each mark their own omissions.

*At the body of a process or of a task scope the offer is described where it is made* (amended on 2026-12-26):
one that is posted, and one that nobody is asked about, `#unanswered`, as soon as its signal ends
(`Interpreter::end_signal`), before a cleanup block runs. §19.11.5: "A lapsed offer that the signal made before
keeps its failure summary." So the summary says what the exception was at its signal, also where a cleanup block
changes it or returns the storage that it lies in. The delivered failure says what it is when it is described.
Such a failure is encoded twice, if restarts were on offer, and each time in a payload of its own.

*At an abort boundary* the two are encoded together, at the export, and lie outside the attempt's chunks (ADR-019
L). They count in one payload, each distinct value once (ADR-016's amendment "one size for what a description
carries"). The rows come first, then the failure's fields, then the summary. So a large failure takes no restart
off the list, and the summary, which mostly repeats what the failure carries, costs little.

- A cleanup block that fails replaces the failure and with it the offer.
- `FailureDescription` gains `lapsedOffer`, `exceptionClass` and `withheld`. `Exception` gains the
  runtime's slot `lapsedOffer`, set where a failure is delivered: by reconstruction, and in the
  `IndependentFailure` or `TransactionFailure` that stands for one, whose description has the same.
  Each entry of an aggregate is a `FailureDescription` and has its own. Where a closed child's
  description is made again for another recipient (ADR-020's amendment), so is its offer, with a new
  identity.
- An exception that crosses a further boundary gets the offer made there or none. Its earlier one is
  not copied (§19.12.11). It survives where that exception is the cause of another: the description of a
  cause holds the lapsed offer that the exception has (§19.11.9; `encode_cause`).
- **A copy keeps the offer.** §28.2 asks a copy for "the same fields", and `lapsedOffer` is one. It
  describes, so nothing is duplicated that acts.
- **Omission is explicit** (§27.6.4). If the rows, the summary or the description cannot be made,
  the failure says so: `isOfferOmitted` is true, on the description and on the exception, and
  `lapsedOffer` answers `nil`, as it does where nothing was offered. The packed minimal record gets a
  flag bit for it (`flags::OFFER_OMITTED`), so that it needs no allocation (F-34.3-752).
  The fault hook of the encoder stands before each of these allocations: the record, what is copied
  out, the rows, the failure's description, the summary, the offer and the causes.
- **The names of a discarded transaction.** `invokeRestart:` through a failure signals
  `TransactionBoundaryError` for a name that its lapsed offer lists and that no restart of the
  receiver has (§18.5). At a process boundary the text gives no such rule: `RestartSelectionError`.

**H.4 The failure of a scope's body keeps its offer** (§10.8, decided on 2026-12-25). It crosses no
boundary: the `ScopeFailure` holds the exception itself as its cause, in the same process. So the
exception's own slot `lapsedOffer` gets the offer, when the scope's exit is over and before the
`ScopeFailure` is made (`Interpreter::keep_lapsed_offer`). The `ScopeFailure` has none through this. A
handler outside the scope can make a plan of `failure bodyFailure lapsedOffer` and run the work again, in a new
process or by `TaskScope run:answering:`.

*The `ScopeFailure` also describes the failure of the body* (amended on 2026-12-26). The exception can be out of
reach: it may lie in storage that a cleanup block of the body returns, or a handler outside the scope later. Then
nobody may read the cause any more, and the offer in it was lost, against §10.8: "The scope failure contains the
failure of the body, with its lapsed offer where it made one (§19.12.11). The offer belongs to that entry, beside
those of failed children."

- *`structured_failure::BODY_FAILURE`*, a twelfth slot, has a `FailureDescription` with the offer in it, made at
  the scope's exit by the rule of §19.11.5 (`Interpreter::describe_failure_of_body`): the class alone where the
  exception cannot be read by then. It is made where the body made an offer, or where the exception lies outside
  the process's own storage and region 0. Any other exception stays readable and had nothing on offer, so the slot
  is `nil`, and nothing is described.
- *`ScopeFailure >> bodyFailure`* answers it, and otherwise describes the cause when it is asked; it is `nil` where
  memory is too short for that, never the packed record of `FailureDescription of:`. *`cause`* is the
  exception, always. Reading one that may not be read is `OwnershipError`, as for every object: an answer that is
  an exception now and a description later would be harder to rely on.
- *A description of the `ScopeFailure`*, such as the outcome of a child or what leaves a transaction, tells the cause
  where it may be read, with the text that it has by then, and with the offer that the body made, or none
  (`children::offer_of_body`). It never takes the offer in the exception: that is of the latest signal, which can have
  ended another scope since, and a plan would choose a restart that this scope never had. `failure cause lapsedOffer`
  still tells of that latest signal. Where the exception may not be read this description stands in its place, with its own causes and its offer, copied for the
  recipient like that of a failed child (`children::description_among_causes`).
- *A cause that a program sets* (`StructuredFailure >> cause:`) is not the body's failure: the slot is `false` then,
  `bodyFailure` answers `nil`, and a description tells the offer that the new cause has itself.
- *A shortage* leaves `true` in the slot, and `isBodyFailureOmitted` answers so. The `ScopeFailure` is delivered all
  the same, also as the minimal one that was allocated at admission.
- *Every failure has the slot*, so no access asks for the object's length. A subclass has the variables of its
  superclass, and `basicResize:` takes no named one away. An image of 0.10 or older is not opened (image format 4,
  ADR-005), and a binary builds images from the kernel of its own release.
- No other failure keeps a live exception as its cause: collections, reductions, actors and `TransactionFailure` hold
  descriptions. A cause that a program has set ends the chain where it may not be read.

- *Described before.* Every offer has its description when the body begins to unwind (H.3). That costs the
  description of the failure, for an error with restarts on offer, and nothing without. A shortage leaves the
  mark of an omitted offer.
- *An earlier offer gives way.* An exception that has left a transaction in the body brings that offer.
  It gets the one made at the end of the body, or none, as its description does at the end of a process.
- *A new signal clears it.* The exception can be taken out of the `ScopeFailure` and signalled again, and
  then the slot would show what an earlier signal had on offer. `begin_signal` clears it, by a store that an
  abort takes back. It leaves alone what a boundary has put into an exception that it made. The two are told
  apart by the description, which names this process and no abort boundary
  (`Interpreter::holds_offer_of_a_body`). The older `ScopeFailure` then shows the new offer in its cause, or
  none, because the two share the exception. Its `bodyFailure` keeps the older one.
- *No store into shared storage*, or where the process may not write the exception any more: the exception goes
  without the offer there, and `bodyFailure` has it.
- The failure of the scope's own `join` leaves the body as the `ScopeFailure` that it is, and gets nothing.

### I. Offer channels

**I.1 Records.** A new module `mt-ledger/src/offers.rs` with two slabs under one lock:

| Record | Holds |
|---|---|
| `OfferChannel` | The supervising process, open or how it was closed (I.4), the queue of its pending offers in posting order, whether the supervisor is waiting |
| `OfferRecord` | The channel, the offering process, whether it waits inside a cleanup block, the state, the description, the answer (number of the restart, arguments) |

The states are `Pending`, then exactly one of `Answered`, `Declined`, `Abandoned`, `Withdrawn`. The
description and the arguments are roots of the collector until the offering process has read them
(§4.12.4). A child's record names its channel; a scope, a collection or a reduction has one channel
for all its supervised children; an independent future or task has its own.

> **Lock order:** actor, scope, child, lease, endpoint, offers. The offers' lock is the last and
> nothing is called under it. Every linearization point of §19.12.8 to §19.12.10 is a change of
> state under this lock.

**I.2 Posting** (§19.12.8):

1. At a process body, or that of a task scope in it, with an open channel, a restart on offer, and no
   cancellation under way or deferred in a cleanup block (§8.4). Else the step is left out.
2. Level 0 settles what is speculative.
3. The description is built and a record reserved. A failure of either is a lapse with the omission
   marked. The fault operation `#offerPost` (`BeforeCompoundAcceptance`, `Reporting`) stands before
   both.
4. Under the lock the record becomes `Pending`, and the supervisor is woken if it waits, unless the
   process is refused.

**Who is refused.** The process looks at the channel three times: before the description, at the
reservation and at the posting, for the description takes time. Each look asks one question under the
offers' lock (`Refusal`): is the cancellation word set, or was the channel closed by a withdrawal
(I.4)?

| Word set, or closed by a withdrawal | Closed otherwise | Outside every cleanup block | Inside one (§8.4) |
|---|---|---|---|
| yes | | The cancellation transfer begins at the signal point | The offer lapses |
| no | yes | The offer lapses | The offer lapses |
| no | no | The process goes on to its offer | The same |

One of the two is enough because the sites do them in different orders. A scope sets the word and then
closes; an abandoned endpoint closes, and the word follows (section K). So no process sees the closing
without the request that went with it, and it ends the same way whether it had posted, was about to, or
had just arrived. Until this rule the first two looks saw a closed channel and nothing else. A child
that arrived after its scope had been cancelled then failed, and the failure took the place of the
scope's outcome, or it did not, as the two happened to meet. The text allows the cancellation there: a
request may be delivered at any safe point (§8.2), and one lies before the look.

The process then waits in `NativeKind::OfferWait { offer, exception, phase }` with
`WaitReason::Offer`. It keeps its frames, leases and borrows, and no worker. Woken, it reads the
state: the restart of an answer is invoked; a decline or an abandonment goes on as unhandled with the
lapsed copy of the description; a withdrawal is the cancellation transfer.

The frame is there before step 1 and does all four. Its receiver is the record of the restarts and,
from step 3 on, the description. Its phase says whether the process has just arrived, is before the
posting, after it, or waits, so that a hold at one of the three checkpoints goes on where it stopped:
`#offerPoint`, before anything of the channel is read, `#offerPosting` and `#offerPosted`. The first
is there for the order that no other point can fix: a request and the closing of a channel between
the last cancellation point of a process and its look at the channel. The state decides, never the word: a
process that was answered applies the answer although a request has arrived since, and takes the
request at its next cancellation point (§19.12.10, "Exactly one takes effect"). A script's error at
one of the checkpoints (`InvalidSchedule`) ends the offer before it is signalled, and nothing
signalled above the frame is offered: the error would arrive at the same checkpoint again, without
end. No answer plan is asked there either, not even that of a transaction which a handler of the
error enters; only a script brings a program there. The error is allocated while the frame waits, so
every step reads the exception and the description from the frame after its checkpoint. The arguments of an
answer lie in an Array that the answering process has made, empty where there are none, so that the
offering process allocates nothing between the accepted answer and the restart.

**The description** is the one that the child's failure would carry (section H): the installed failure
encoder describes the exception with its record, and the offer is taken out of the result. One encoder
so decides what a summary may say, whether the offer waits or has lapsed. A description is a completed
value, so its disposition is never written: a copy without one is posted, and when the offer ends
without an answer, a copy with the disposition goes with the failure. All have the same identity
(`isSameOfferAs:`), and the encoder takes the last as it is. This happens at the body of a process only,
never at an abort boundary, so no rollback can discard it.

**I.3 Whoever requests a cancellation ends the offer.** A request has three steps, always in this
order:

1. It sets the cancellation word.
2. It takes the offers' lock and ends the pending offer: `Withdrawn`, or `Abandoned` where the
   record says that the process waits inside a cleanup block.
3. It wakes the process.

Posting reads the word under the same lock. So a request finds the offer, or the posting finds the
request, and no answer is accepted after a request (F-34.3-684, F-34.3-738). A process woken before
step 2 would find its offer still pending. Outside a cleanup block it would see the word. Inside one
the request is deferred, so it would park again, and nobody would wake it.

| Source | Where the steps are |
|---|---|
| A sibling's failure or cancellation, the owner's cancellation of the scope (§10.5), an accepted enclosing cancellation, a failure of the scope's body, the exit from a collection, a fatal end of the owner | `ScopeRecord::cancel_members`, all three for all members |
| A task's `cancel`, a cancellation capability, an abandoned endpoint's producer | `Ledger::request_cancel`; the caller wakes |
| The clean-up of a host after a test | `Ledger::request_cancel_since`, `request_cancel_descendants`; the caller wakes |

An abandoned endpoint ends the offer before the word is set (section K). Its channel says until then
that it was closed by a withdrawal (I.2).

**Who wakes an offering process** is whoever ended its offer, also where no cancellation reaches it:
who answered or declined, and who closed the channel (I.4). The functions of `offers.rs` wake nobody
and say whom to wake. No other wake may be relied on for it.

**Every reason to wait, and who wakes when it ends.** A wake ends one park and may arrive while the
process is parked for something else, at a checkpoint for example. It is spent there. Therefore no
step takes a wake for the event: each looks at the state again before it parks, and whoever changes
the state does so before it wakes.

| Waiting | For | Woken by | Where the state is read again |
|---|---|---|---|
| Offering process, `WaitReason::Offer` | The end of its offer | Answer, decline: the answering process. Request: its source, after step 2. Closing: whoever closes. | `step_offer_wait`, `take_ended_offer` |
| Offering process held at `#offerPoint`, `#offerPosting` or `#offerPosted` | The release by the script | The script. A cancellation that can be delivered ends the hold and withdraws its entry | The same step: an offer that ended during the hold is found after it |
| Supervising process, `WaitReason::Future` | The settlement of the producer | `settle`, through the child's waiters | `offerAwait`, from the handle |
| The same | An offer | The posting, if the channel notes that the supervisor waits (`awaited`). The note is made in the look that finds no offer, under one lock | `offerAwait`, `next_offer` |
| Supervising process in a claim, `WaitReason::Claim` (K) | The endpoint's leaving `Pending` | The producer's publication or endpoint step, through the endpoint's waiters | `endpointAwaitOffer`, under the endpoints' lock |
| The same | An offer | The posting, as above | `endpointAwaitOffer`, `next_offer` |
| Supervising process in a join, `WaitReason::Scope` | The settlement of the scope | The settlement, through the scope's waiters | `await_settled`, before the offers |
| The same | An offer | The posting, as above | `deliver_from_join`, before every park |
| Supervising process held at `#scopeJoinParked` or `#awaitOutcomeParked` | The release by the script | The script. A posting in the meantime spends its note and its wake on the hold | The step after the release looks for offers first |
| Supervising process that waits for something else inside a handler | That | Its own source | A posting finds the note cleared or spends it. The wait resumes with a look when the handler returns |

The alternative, that the waiting process ends its own offer when it next runs, leaves a gap in
which an answer given after the request is accepted.

**I.4 Closing.** `close_channel` ends each pending offer and marks the channel closed, in one of two
ways. The channel keeps which for a process that arrives later (I.2), and the first closing stays. The
caller wakes the processes.

| `Closing` | A pending offer ends as | Used where |
|---|---|---|
| `Abandon` | `Abandoned` | The body of a scope ends and nobody has cancelled the scope; the supervising process terminates |
| `Withdraw` | `Withdrawn`, or `Abandoned` inside a cleanup block | The body of a scope ends whose cancellation was requested before: by the owner's `cancel`, by the owner's own cancellation, by the failure of the body, or for a member that failed. A `Pending` endpoint is abandoned, by `abandon` or by the end of the receiving process |

`Ledger::close_scope_channel` reads the scope's word to choose. The channel of an operation or of a
single child is not closed when that settles: its record goes, and the index of a channel that has gone
reads as closed by `Abandon`. Closed when:

| Event | Remark |
|---|---|
| The body of the scope exits | A failure or a cancellation of the body requests the children's cancellation **before** it closes, so their offers end as withdrawn (question 1). `begin_scope_exit` therefore requests, closes the channel and closes the scope, in this order (it closed the scope first until 0.9.2). A body cancelled after its last child had completed so records Cancelled, as §10.5 asks |
| The operation settles, the child ends | Nothing can be pending. An exit through a handler requests the cancellation and leaves the channel open, unlike a scope's: an invocation just before its offer point then ends as cancelled. With a closed channel it failed, and the failure replaced the handler's transfer, or did not, as the two happened to meet |
| The supervising process terminates | In settlement, after its unclaimed endpoints are abandoned and before its outcome is published (Companion §1.1). A process that supervised is marked so; any other pays one test |
| A `Pending` endpoint is abandoned | Section K |

### J. Delivery

Settled while it was built:

| Case | What happens |
|---|---|
| `awaitOutcomeOrOffer` in the handler of the same offer | Answers that offer. "Not delivered again while its handler is running" is said of the condition; the data delivery answers "a pending offer" |
| The result of an unsupervised fork | Its wait delivers the offers of the supervised siblings, because the text names the waits on the scope. A settled fork has no wait and delivers nothing |
| `ScopedResult >> awaitOutcomeOrOffer` | Does not exist: the text gives the data delivery to futures and tasks |
| `awaitOutcomeOrOffer` of an unsupervised producer | `OwnershipError` for everyone, its creator too: it has no supervising process |
| `exception` and `result` of a future | Deliver as `value` does. `watchSettlement` waits for nothing and delivers nothing, and a posting is no event for the process that watches |

**J.1 Where.** The wait of a supervised child's observation: `value`, `join` and `awaitOutcome` of
a future or task by its creator; `join` and `nextSettled` of a scope and `value` of a scoped result by the owner, for
all supervised children of the scope; the settlement wait of a collection or reduction by its
invoker; `claim` (section K). The exit of a scope without `join` delivers nothing.

**J.2 How.** The condition must be an ordinary signal in the supervising process. For a wait that is
a primitive, the primitive fails whenever it would park and the caller supervises, whether or not an
offer is deliverable at that moment. A supervisor that parked in it would be woken by a later
posting in a wait that delivers nothing. The method's body then loops:

```smalltalk
value [
	<primitive: #futureValue>
	^ self privateDeliverOffers value
]

privateDeliverOffers [
	| offer |
	[ (offer := self primAwaitOffer) isNil ] whileFalse: [ offer privateDeliver ]
]
```

`primAwaitOffer` waits for an offer or the terminal outcome and answers `nil` for the latter. (In the
corpus it is `privateAwaitOffer: aBoolean`; `true` is the data delivery of J.4, which leaves out no
offer.) A settled or unsupervised observation takes the path of today. The frame of a scope's join and of a
collection sends `privateDeliver` above itself. The handler runs under the cancellation mask that
the wait was entered with: the frame gives its own up for as long, which it notes in itself
(`JoinDelivery`), and takes it again at its next step.

```smalltalk
LiveOffer >> privateDeliver [
	<primitive: #deliveryMarker>
	(RestartOffered on: self) signal.
	self privateDecline
]
```

- An offer is **being handled** while such an activation for it is live on the supervisor's stack,
  by the walk of ADR-040 C. Delivery takes the earliest pending offer that is not. A handler that
  leaves needs no undo: its activation goes and the offer is deliverable again (F-34.3-735). An
  activation that has ended does not count, although its frame is still there: a supervisor that is
  cancelled while its handler runs, and whose cleanup block waits for the same future, is delivered
  the offer again. If the frame counted, both would wait for ever.
- **The condition asks its signal first.** `answer:…` and `decline` of a `RestartOffered` that was kept
  beyond its handler signal `CannotReturn` before any effect, and the offer stays pending: to answer
  through the condition is also to resume it (§19.12.9), and a signal that has ended cannot be resumed
  (§5.5.6). The question is `exceptionResume` without an argument, which allocates nothing: a handler
  may have sealed the selected region. The text does not name the case. The `LiveOffer` takes a later answer, as data.
- `privateDecline` has no effect unless the offer is still pending. So a resumption without an
  answer and an absent handler decline (F-34.3-734).
- `RestartOffered` is a resumable direct subclass of `Exception`, whose default action answers
  `nil`. It is no `Notification`: a handler for progress messages would otherwise end the
  observation. A handler for `Exception` does receive it, as it receives every condition.
- `answer:`, `answer:with:`, `answer:withArguments:` and `decline` of the condition act on the live
  offer and resume the condition. If the offer has ended meanwhile, they only resume.

**J.3 Leaving through a handler.** A transfer out of a future's or a scope's observation ends the
observation and nothing else. The frame of a collection or reduction stops the unwinding, as the
exit frame of a scope does: it turns into that frame (`ScopeExit`, with the transfer), which
requests the cancellation, settles every invocation, disposes of the endpoints and then lets the
transfer continue or signals the failure that was established (F-34.3-685, F-34.3-686, F-34.3-736).
The cancellation is recorded as that of an owner who cancels a scope (`CancelSource::Scope`), which
the operation contains. An error that leaves the handler is one of these transfers and no failure of
the operation: its own handlers were asked before anything unwound.

The exit frame requests it once the handler's cleanups have run, since a cleanup of a return or a `retry` can
still choose another way. Two exits are certain and request it where they begin (0.10.0; ADR-018 E.6): the
invoker's own cancellation, accepted in the handler (§8.6; `Interpreter::cancel_bodies_above`), and a failure
that nobody handles, on its way to the end of the body or the process around
(`Interpreter::cancel_failing_body`). Until then a cleanup of the handler that waited for another invocation
waited for ever. Both ask for everything that they leave, the operations around this one and the children of
the scope: the cleanup of an invocation here may wait for one of those, and the exit waits for the invocation.

Neither of the two is undone by the exit: a failure of another invocation takes the place of what was leaving
and is found by no handler of the body, which has failed or been cancelled (ADR-003's amendment on the end of
a body, "An operation on the way"). A handler there would otherwise go on in a body whose children had been
cancelled, and an operation around it would answer without the results of the invocations it had asked to end.

**J.4 As data.** `awaitOutcomeOrOffer` of a supervised future or task waits in the same way and
answers the live offer or the `Outcome`. It signals neither.

**J.5 A live offer** is a runtime object bound to the supervising process, refused at every
boundary as the other owner-bound handles are. It holds the packed index of the record, whose
generation makes a stale one harmless, and the description. No program reads a slot of an object of
the runtime's, so `description` is a primitive (`offerDescription`), and it answers every holder: that
is all an alias in another process conveys (§19.12.9). An answer or a decline is checked in this order,
before any effect:

| Check | Error |
|---|---|
| Inside a transaction | `TransactionEffectError` |
| The caller supervises | `OwnershipError` |
| The offer is pending | `OfferStateError`, or no effect through the condition |
| The name is listed, the arguments fit the declaration | `InvalidAnswer` |
| Each argument is admissible for the offering process | `BoundaryViolation` |

The state is tested again under the lock when the answer is installed. A copy or a reflective
instance answers nothing. (F-34.3-618 and F-34.3-619 ask that of every one-shot object; they are
known deviations of 0.10.0, and R6 shows its part without the ID.)

### K. Transfer results

- **A supervised future or task with a transfer result** is accepted only if its receiver is bound
  to the creating process, else refused before acceptance with `InvalidArgument`; an actor's
  endpoint is refused too (F-34.3-743; question 6). A receiver that a turn creates names the turn's
  process, but what it receives is the actor's, so a turn's supervised creation is refused as well.
- `claim` delivers as J.2 says. The endpoint stays `Pending` until the producer publishes. The
  primitive fails into its method where it would park and its caller supervises, and the method loops
  over `endpointAwaitOffer`. No other operation delivers: a task's observation of such a producer has
  no supervising process and waits for the settlement alone.
- `awaitOutcomeOrOffer` of the receiver answers the live offer or an `EndpointOutcome`: `ready`,
  `claimed`, `abandoned`, `failed` with the description, `cancelled` with the description. It never
  carries the result and claims nothing.
- **Who may ask.** The receiver is a reference that crosses boundaries, so any process can hold it.
  `awaitOutcomeOrOffer` is `OwnershipError` for every process but the recipient, before the endpoint is
  looked at, and for the recipient too where its producer has no offer channel, as for a future. The
  answer does not depend on when the question comes: the handle has the supervising process in
  `transfer_receiver::SUPERVISOR`, since the endpoint's record goes when the endpoint has settled, and
  nothing else tells then. No program can read the slot.
- **The endpoint's record names the producer's channel** (`EndpointRecord::channel`, set by
  `bind_producer`). The channel is the child record's and goes with it; a stale index has no effect.
  The endpoint needs the name because its abandonment closes the channel under the endpoints' lock,
  where the child's record must not be read.
- **Abandonment** of a `Pending` endpoint is one event under the endpoint's lock: the state becomes
  `Abandoned`, and under the offers' lock the channel closes and the offer ends, `Withdrawn` or, in
  a cleanup block, `Abandoned`. No state shows an abandoned endpoint with a pending offer
  (F-34.3-746).
- **The cancellation word follows.** It lies in the child's shard, which comes before the endpoint
  in the lock order. So it is set after the endpoint's lock is released and before the producer is
  woken. Nothing can be answered in between, because the offer has ended and the channel is closed.
  A producer that reads `Withdrawn` takes the cancellation transfer from that state alone, whether
  or not it sees the word yet. One that has not posted reads the same from the channel, which was
  closed by a withdrawal (I.2). So no producer sees the closing without the request, and the two are
  one event for it, as §19.12.12 has them.
- **Termination of the receiving process** has the same effects (§4.20.4). The sweep of 0.9.2
  (`Ledger::abandon_endpoints_of`) abandoned and did not request the cancellation: the producer ran
  to its end, where an explicit `abandon` cancels it. The request is added for every producer,
  supervised or not, with the same split and without allocating. The sweep's second pass already
  takes the records whose producer has not finished in batches, with no ledger lock held; it is the
  place for the word and the wake. *Built* as slice R7a, before the offers (ADR-011's amendment).
  The first pass closes the channel, which ends the offer, in the event that abandons the endpoint.
  The settlement of the process sweeps its endpoints before it closes its other channels, so such an
  offer ends as withdrawn.
- **The termination does not wait for the producer.** A producer cancelled by it may still run a
  cleanup block when the receiver's termination is established. The block runs once and to its end,
  and the producer settles as cancelled.
- **`parallelCollectTransfer:`** is supervised whatever its receiving domain, an actor turn included
  (§11.9.8). Its endpoints stay private to the operation. An exit through a handler disposes of them
  and of the published units before the transfer completes.
- **Open: whether an answer may carry a transfer-unit descriptor.** §11.9.8 says, citing §7.5, that
  none crosses as an argument of an answer; the table of §7.5 lets it cross, since it grants nothing,
  and keeps back the transfer-result descriptor and the transfer argument. As built, an answer
  accepts a `TransferUnit` and refuses a `TransferResult`.

### L. Transactions, candidates, Level 0

- Creating a supervised child, answering, declining and waiting for an offer are forbidden in a
  transaction and signal before any effect (F-34.3-749). Making a plan and reading a description are
  ordinary allocation and reads.
- An applied entry inside a transaction is a step of it. The reads of its witness are those that the
  signal depended on; the plan is immutable. A retry begins with new counts.
- A candidate of a transaction-compatible collection applies its plan provisionally, in its own
  frames, and the application vanishes with them (F-34.3-730). Its lapsed offer is built when its
  failure is exported, which happens only once it is established (§20.5).
- For Level 0, posting, delivering, answering, declining and waiting are barriers. A speculative
  execution that reaches an offer point with a channel stops there.

### M. Primitives, layouts, versions

| Primitive | Of | Stage |
|---|---|---|
| `restartDeclaration` | the check and copy of a declaration | R4 |
| `planMarker`, `answerPlanMake`, `offerPlanFor` | the plan's activation, `AnswerPlan class`, `OfferDescription` | R5 |
| `offerAwait`, `offerAnswer`, `offerDecline`, `offerDescription`, `deliveryMarker` | futures, tasks, scopes, `LiveOffer` | R6 |
| `endpointAwaitOffer` | `TransferReceiver` | R7 |

`offerDescription` is a primitive because no program may read a slot of an object that the runtime made.
It answers every holder (§19.12.9), and it is allowed inside a transaction, where a live offer is neither
answered nor declined.

**Everything that changes a layout comes with R4**, under runtime layout 14, which the branch shares
with the array literals (ADR-042). Of the stages after it R7 adds one slot, the last row:

| Layout | Change |
|---|---|
| Well-known classes | `OFFER_DESCRIPTION`, `LIVE_OFFER`, `ANSWER_PLAN` at the next free positions, from 77 |
| `failure_description` | Three slots after `ORIGIN` |
| `exception_escape_schema` | Two slots after `CAUSAL_LIMIT`: resumption kind, summary alternatives |
| `Exception` | The runtime's slot `lapsedOffer`; the slots of its subclasses move by one |
| `CapturePlan` | Two fields |
| `future_object` | `SUPERVISOR` after `KIND`: the pid of the supervising process or `nil`, written at creation |
| `transfer_receiver` | `SUPERVISOR` after `ORIGIN`, as in `future_object`: written once, when the producer is accepted (R7) |
| `offer_description`, `live_offer`, `answer_plan` | New; a live offer holds its record, its description and the pid of its owner |

Positions and slots are named through their constants only (`mt_core::layout`; the elements of the
rows inside an offer and a plan in `offered_restart` and `answer_plan_row`). In `lapsedOffer`, of a
description or an exception, `true` stands for an offer that could not be described (H.3), so that
the mark needs no allocation; the accessors answer `nil` for it. A fallback summary is told by its
delivery, `#fallback`. The three pids are there because the caller is checked before the state (J.5),
and a settled producer or an ended offer has no record to ask. The errors, the condition, the entry
and endpoint-outcome values are ordinary classes of the corpus, found by name where the runtime
signals them. The object header and the bytecode (version 2) do not change.

**Sizes.** `NativeKind` stays at 48 bytes and `Pending` at 32. That was measured on a copy of the
definitions of `frame.rs` with this record's and ADR-040's additions (`Termination::Unhandled` with
two operands, `OfferWait`, `Pending::Restart`, the flag `pass`); the unchanged copy gives 48 and 32
as well. `Frame` therefore stays at 160. `Marker` stays at 2: `Governed` has one byte of payload.
The assertions in `mt-process` hold all of it.

## Stages

R4 comes first and carries the shared parts. R5 and R6 can then be built at the same time: R5 fills
the first step of `offer_point`, R6 the second. R7 comes last. Every new test runs under both
executors, with the JIT on and off.

| Stage | Builds | Files | Needs |
|---|---|---|---|
| **R4** Offerable restarts and descriptions | B, C, D, H; `offer_point` with the lapse; M's layouts; the two facets of G, refused with `InvalidCapture` until R5 and R6 | `mt-core/src/layout.rs`; `mt-syntax/src/tonel.rs`, `mt-boot/src/lower.rs`, `live.rs` (schema header, plan literal); `mt-authority/src/boundary.rs`; `mt-facilities/src/failure.rs`; `mt-tx/src/export.rs`; `mt-process/src/frame.rs`; `mt-interp/src/unwind.rs`, `transactions.rs`, `executor.rs`, `capture.rs`, `plans.rs`, new `offers.rs`; `mt-ledger/src/lib.rs` (the flag); corpus `Kernel-Exceptions`, `Kernel-Concurrency`, `Kernel-Closures` | R2 (restarts), R3a (forwarding from inside), array literals (layout 14) |
| **R5** Answer plans | E, F, G for plans | `mt-process/src/frame.rs` (marker); `mt-interp/src/offers.rs`, `unwind.rs`, `send.rs`, `structured.rs`, `families.rs`, `invocations.rs`; `mt-authority/src/boundary.rs`; corpus `Kernel-Exceptions`, `Kernel-Transactions`, `Kernel-Structured`, `Kernel-Concurrency` | R4; nothing of R3b |
| **R6** Offer channels | I, J, G for channels | new `mt-ledger/src/offers.rs`, `scopes.rs`, `lib.rs`; `mt-process/src/lib.rs` (`WaitReason`), `frame.rs`; `mt-facilities/src/futures.rs`, `tasks.rs`; `mt-interp/src/structured.rs`, `executor.rs`, `offers.rs`; corpus `Kernel-Concurrency`, `Kernel-Structured` | R4; scope cancellation (R1) |
| **R7** Transfer results | K | `mt-facilities/src/endpoints.rs`, `transfer.rs`; `mt-ledger/src/lib.rs` (the sweep); `mt-interp/src/structured.rs`; corpus `Kernel-Transfer`, `Kernel-Structured` | R6; R5 for the plan form |
| **R8** Compiled code, Level 0, diagnostics | L; wait chains: the kind `offer`, a known edge to the supervisor and whether it is at a delivery point (§31); the guide | `mt-jit`, `mt-interp/src/level0*.rs`, `actor_diagnostics.rs`; `docs/understand/programming-model/`, `docs/use/cli.md`, the web tools' help | R5 to R7 |

**Required tests** (F-34.3-):

| Stage | Rows |
|---|---|
| R4 | 641, 646 (offers), 650, 690, 695 to 703, 705 to 707, 752 |
| R5 | 338, 687 and 691 to 694 (plan), 709 to 730, 400 to 403, 409, 328 (plan); 339 and 340 (plan) |
| R6 | 684 to 686, 687 (no live offer), 691 to 694 (answer), 704, 708, 731 to 742, 749 to 751 |
| R7 | 339 and 340 (answer), 341 to 346, 542, 743 to 748 |
| R8 | None of its own: the rows of R5 to R7 again, where speculation and compiled code can reach them |

A row in two stages gets its ID in the later of the two: a test carries an ID only if it shows all
of the row. Three tests belong to no row:

- R5: an entry applied in a stretch that Level 0 executes speculatively and then recovers. The count
  is that of the valid execution, with the plan's activation outside the stretch.
- R6: a supervisor cancelled while its offer handler runs, whose cleanup block in that handler waits
  for the same independent future. The offer is delivered again and both processes end.
- R7: a producer cancelled because its receiving process has ended, with a cleanup block that still
  runs after that termination is established. The block runs once and to its end, the producer
  settles as cancelled, and the termination does not wait for it. *Written* with slice R7a, as the
  first order of F-34.3-031, which that row shows.

Races (684, 738, 746, 747) are ordered with checkpoints and `ScheduleScript`. The tests of R4 read
the lapsed offer. That a listed restart can be chosen (701) needs R5 and R6: ConformanceFallbackOfferTest
shows it for each reason of a fallback summary and for each way in which an offer reaches its reader.

What a stage hands to the next one: R4 the list of section B as one function, the description and
`offer_point`; R5 nothing that R6 needs; R6 the two functions that end the offer of a process and
close a channel, which R7 calls under the endpoint's lock. Neither takes another lock.

## Consequences

- A program that declares no offerable restart, supplies no plan and asks for no channel runs as
  before. It pays one walk of the frames when an exception leaves a process or a transaction, and
  one test when a process terminates.
- A supervised child holds its leases while it waits, without a limit in time. A supervisor that
  never reaches a delivery point leaves it waiting (§19.12.10). So can a handler that itself waits
  for the child it is asked about. Both show in the wait chains.
- An application's exception that overrides `defaultAction` runs that method before its process's
  plan is asked. At a transaction the plan is asked at once.
- The slots of application exceptions move by one. Images are rebuilt with layout 14 anyway.
- `begin_scope_exit` requests the cancellation before it closes the scope. By reading, no program
  without offers can tell the difference; R6 is to show it with the tests of a scope's exit.
- Not built in 0.10.0, as the text allows: plans and channels for actor requests, a timed
  abandonment, live offers across an abort boundary, restarts that a facility establishes of its own
  accord.

## Questions on the text, and how they were settled

The readings below are what is built. The administrator approved wording for them on 2026-12-25, and the
text says it now; for the third they decided otherwise: the
answer is to be recorded when the exception is signalled.

1. **§19.12.10, a pending offer when the scope's body fails.** The section says both that a failure
   of the owning scope's body cancels a waiting child "and withdraws its offer", and that the
   channel closes when the body exits, which abandons a pending offer "unless cancellation delivery
   withdraws it first". *Settled:* withdrawn. The failure of the body is the reason for both, and
   the cancellation comes first; a normal exit abandons (F-34.3-737).
2. **§19.12.4, the offer point of a process body and the default action.** The text does not say
   that the default action has run when the offer point arises. *Settled:* it has. Whether a signal
   ends the process is known only then. Proposed wording: "In a process body, the default action
   runs first; the offer point arises where it would end the process." "The exception's unhandled
   behavior runs" (§19.12.10, after a decline) then means the report and the termination, and the
   default action does not run twice.
3. **§19.12.2 and §19.12.3, `#resume` for a class whose `isResumable` computes its answer.**
   Building an offer runs no application code, so the runtime cannot ask. Settled at first by leaving
   `#resume` out. *The administrator's decision of 2026-12-25:* the class is asked once, as the signal
   begins, and the answer is recorded with the signal (ADR-040 B). The offer reads it, and lists `#resume`
   for such a class as for any other.
4. **§19.12.6, a `Warning` or `Notification` that leaves a flattened block governed by a plan.** Its
   handler search goes on in the enclosing transaction, which §19.12.4 calls an offer point; the
   same section says that one whose default action continues reaches none. *Settled:* the second:
   the plan is not asked, as at an abort boundary (§18.1). One that `pass` or `outer` forwards is asked
   in both places; one that a handler signals again with `signal` in neither.
5. **§19.12.3, more restarts than the limit.** *Settled* by the administrator on 2026-12-25: the limit
   shortens the description alone. It lists the 32 innermost and marks the cut; a plan still finds a
   restart that was cut. Until then a plan saw the shortened list.
6. **§19.12.12, the error of a supervised transfer producer with a foreign receiver.** The text
   names none. *Settled:* `InvalidArgument`.
7. **§19.12.11, answering a description of an offer that is still pending**, taken from a live
   offer. The text speaks of lapsed ones. *Settled:* `OfferStateError` too: a description is never
   the endpoint. The message text says so, because "no longer pending" would be wrong there.
