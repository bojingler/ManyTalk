# Work over a receiver in another process

*A corpus idiom (slice A13), not one of the examples of spec §33.6. Executable form:
`ExampleWorkOverAReceiver` with the fixture `ExampleSavings` in
`corpus/Examples-ProgrammingModel/`.*

The first thing a Smalltalk programmer types to run something in the background is

```smalltalk
[ self compute ] future
```

and in ManyTalk it fails for nearly every receiver. Lexical `self` is an immutable binding to the
receiver and receives no boundary exemption (§6.8.4); an identity object belongs to the process or
actor that created it, and process- or actor-owned storage crosses into another process only
through scoped borrowing or a transfer protocol (§6.8.7). An independent future has neither, so the
boundary refuses the block before the future exists.

## What ManyTalk tells you

The compiler knows the block's capture manifest. When a block literal is sent to a boundary
operation — a method declaring `<boundaryBlock: position kind: #independent>` or `#structured`,
such as `future`, `Task execute:`, `Generator on:`, `asSafeCallable`, `fork:` and the parallel
collection operations — and the block captures `self` of an identity class (written, or reached
through an instance variable or `super`) or a `var` cell its plan does not snapshot, the compiler
warns:

```text
the block of #future captures self (through balance and rate); an ExampleSavings owned by a
process or an actor cannot cross the boundary (BoundaryViolation at run time): bind the values
the block needs to temporaries before it, or make ExampleSavings an actor and send it requests
(inside a turn, capture Actor current rather than self)
```

It is a warning, not an error: whether `self` crosses depends on the receiver — a value, a class
or an object of a shared region crosses — and a method that never runs, or runs only on such
receivers, must still compile. `manytalk build` prints the warnings, `manytalk run --eval` prints
them before running, the web workspace shows them beside the result, `Compiler warningsFor:`
answers them, and `manytalk lint` reports them as `boundary-capture` findings (a gate of
`scripts/check.sh` for the corpus; a test of the rejection itself declares
`<expectsBoundaryRejection>`). At run time the failure names the capture as well:

```text
BoundaryViolation: the block cannot be spawned: it captures self (an ExampleSavings): a
process-owned object cannot cross the boundary: only values, shared objects and protocol objects
may; bind the values the block needs to temporaries before it, or make ExampleSavings an actor
and send it requests (inside a turn, capture Actor current rather than self)
```

## The idioms

**Bind the values first.** Temporaries are assign-once bindings (ADR-012), and a binding to a value
crosses by copy:

```smalltalk
ExampleSavings >> interestInBackgroundFor: years
    | amount percent |
    amount := balance.
    percent := rate.
    ^ [ amount * percent * years // 100 ] future
```

A collection the work needs crosses as a value or a read-only copy (`asReadOnlyCopy`), not as the
receiver's own mutable collection.

**Make the receiver an actor and ask it.** The state stays with one owner; other processes send it
requests and wait on the answers:

```smalltalk
savings := (Actor spawn: ExampleSavings with: (ActorSpec build: [ :spec |
    spec name: 'savings'; arguments: #(1000 5) ])) reference.
(savings request: #interestFor: with: 3) value.          "150"
```

Inside a turn the behaviour is actor-owned, so a future started there captures the actor's
reference, `Actor current`, and asks the actor — never `self`:

```smalltalk
ExampleSavings >> interestFor: years into: aSharedStorage
    | me |
    me := Actor current.
    [ aSharedStorage at: 1 put: (me request: #interestFor: with: years) value ] future.
    ^ #started
```

**Lend the receiver to structured work.** A fork or a parallel collection may capture `self` when
its `under:` plan borrows a footprint covering the receiver — which therefore lives in an explicit
region:

```smalltalk
region := OwnedRegion create.
savings := region allocateDuring: [ ExampleSavings balance: 1000 rate: 5 ].
savings interestsFor: #(1 2 3)
    under: (BorrowRequest readOnly: region control wholeRegionFootprint).   "#(50 100 150)"

ExampleSavings >> interestsFor: someYears under: aPlan
    ^ someYears parallelCollect: [ :years | self interestFor: years ] under: aPlan
```

A region that is lent as a whole takes no allocation (§4.12.2). So do not select it around the
operation: the callbacks would allocate in it by default, and the plan is refused with
`InvalidFootprint` (§4.21.6).

**Transfer the inputs** — moving owned storage into an independent future — needs an input-transfer
facility, which §6.8.7 allows but ManyTalk does not have yet; it is deferred (decision D27,
[decisions.md](../../maintain/decisions.md)).
