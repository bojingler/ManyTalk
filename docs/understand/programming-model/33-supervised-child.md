# Example 33 — A supervised child asks the owner of its scope

Spec: §33.6 item 33, §19.12.8, §19.12.9. Executable form:
`corpus/Examples-ProgrammingModel/Example33SupervisedChild.class.st` (matrix row E-33.6-33). Run it
with `manytalk test --filter Example33`.

```smalltalk
TaskScope run: [ :scope |
    | total |
    total := scope forkSupervised: [ self totalOf: #(3 nil 4) ].
    [ scope join ] on: RestartOffered do: [ :offered |
        offered answer: #useValue with: 5 ].
    total value ]
```

`totalOf:` offers a value in the place of a missing amount. The declaration after `offering:` says what
the block takes, and only a restart with a declaration is offered outside its process:

```smalltalk
[ each ifNil: [ Error signal: 'an amount is missing' ] ]
    withRestart: #useValue
    offering: { #value -> #scalar }
    do: [ :value | value ]
```

1. The second amount is missing. No handler in the child takes the error, and the child stops at the
   signal. Nothing has unwound: the partial sum is 3.
2. The owner waits in `scope join`. `RestartOffered` is signalled there. `offered description` has the
   error's class and text and the names of the restarts.
3. `answer:with:` checks the name and the argument, wakes the child, and the join goes on waiting.
4. The child leaves the block of `withRestart:offering:do:` with 5 and adds the third amount. `total`
   is 12.

What the handler does decides:

| The handler | The child | The join |
|---|---|---|
| `offered answer: #useValue with: 5` | goes on at its restart | waits on, and returns |
| `offered decline`, or it resumes otherwise, or there is no handler | fails with its first error | signals `ScopeFailure` |
| leaves the join, with `offered return: x` for instance | still waits; the next `join` asks again | is left |
| `scope cancel` | is cancelled, runs its cleanup blocks | returns once all have settled |

The body of a scope that ends without a join asks nobody. A child that waits then fails.

The same works for a child of its own: `futureSupervised` and `Task executeSupervised:`, asked for at
`value`, `join` or `awaitOutcome`. `awaitOutcomeOrOffer` answers the offer as an object, without a
condition. For the callbacks of a parallel operation it is `parallelCollectSupervised:`.

Whoever creates a supervised child must wait on it, since it may wait for them. A division by zero offers
`#resume` without any restart around it, so this never ends:

```smalltalk
child := [ 1 / 0 ] futureSupervised.
[ child isPending ] whileTrue: [ Processor yield ]
```

`child awaitOutcome` in the place of the loop asks the creator, and without an answer the child fails.

A child that hands its result over (`futureTransferTo:under: CapturePlan supervised`) is asked for at the
`claim` of its receiver. The answer brings data, and the child builds the unit from it.
