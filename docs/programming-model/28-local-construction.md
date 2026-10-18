# Example 28 — Explicit local construction after allocation redelegation depth is exhausted

Spec: §33.6 item 28, §4.22.12.5–4.22.12.6, §6.2, §11.3, §11.5–11.6. Executable form:
`corpus/Examples-ProgrammingModel/Example28LocalConstruction.class.st` (matrix rows E-33.6-28
and R-4.22.12.5-01, the explicit local fallback pattern as `TreeBuilder class >>
build:allocating:`). Run it with `manytalk test --filter Example28`.

## The branch is chosen before acceptance

§4.22.12.5's builder checks its depth before it builds the children:

```smalltalk
children := growth remainingRedelegationDepth = 0
    ifTrue: [ plan children collect: [ :childPlan | self buildLocally: childPlan ] ]
    ifFalse: [ plan children parallelCollect: [ ... ] under: (AllocationRequest fromLease: growth named: #growth) ].
```

`buildLocally:` is an ordinary synchronous recursion: it creates no structured child, runs in the
builder's own logical process and inherits the builder's selected allocation domain — every node
is allocated under the builder's own lease and belongs to the owner's region, like the parallel
build's. The branch is an application decision taken before the alternative operation is
accepted; the runtime never converts an accepted parallel collection into a local loop, nor
retries a failed one locally (§4.22.12.5–4.22.12.6).

The pattern test (R-4.22.12.5-01) drives both branches and checks which one each builder took,
not only the result: with depth 0 the root builder's process built every node; with depth 1 each
child of the root was built by a callback of its own and each built its own children locally.

```smalltalk
local := self build: plan in: region depth: 0.
parallel := self build: plan in: region depth: plan height.
local shape = parallel shape.     "true"
local builders size.              "1"
parallel builders size.           "7"
```

## The branches are not equivalent

They answer equal trees, but code that observes the difference sees it (§4.22.12.6). The example
demonstrates each difference ManyTalk has today:

| Observation | Local branch | Parallel branch |
|---|---|---|
| Process identity | `Processor activeProcess` is the builder's | every callback is a logical process of its own (§11.1) |
| Dynamic context | the builder's own bindings | the inheritable bindings of the collection's snapshot: a binding to a process-owned object shows its default (§6.2, §11.3; `DynamicBinding`) |
| Handler boundaries | an exception reaches the builder's handlers as itself | it is a child failure; the builder's `on: ZeroDivide` never sees it, a `CollectionFailure` naming it arrives instead |
| Failure aggregation | the first exception stops the loop | every callback settles; one `CollectionFailure` names the failed callbacks by input position — which of several failed before the others were cancelled depends on the schedule (§11.6) |
| Non-local return | `^` returns from the builder's method | `^` is `CannotReturn`, a child failure (§11.5) |
| Child rollback | — | inside a transaction each callback is a closed child transaction (§4.22.9; stage 6) |

```smalltalk
seen := ExampleContext binding value: owned during: [
    Array
        with: (#(1 2) collect: [ :i | ExampleContext binding value == owned ])     "#(true true)"
        with: (#(1 2) parallelCollect: [ :i | ExampleContext binding value ]) ].   "#(#unbound #unbound)"
```

A scheduler that runs a collection's callbacks on one worker is not this fallback: physical
serialization preserves the logical callback structure (§4.22.12.6), and the reference executor's
single worker shows the same parallel-branch observations as fifteen workers do.
