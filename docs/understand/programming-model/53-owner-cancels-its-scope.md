# Example 53 — An owner that cancels its scope, and an owner that is cancelled

Spec: §33.6 item 53, §10.5 ("Scope cancellation by the owner"), §8.9. Executable form:
`corpus/Examples-ProgrammingModel/Example53OwnerCancelsItsScope.class.st` (matrix row E-33.6-53). Run
it with `manytalk test --filter Example53`.

```smalltalk
TaskScope run: [ :scope |
    | near result |
    near := scope fork: [ self quoteFrom: #near ].
    scope fork: [ self quoteFrom: #far ].
    result := near value.
    scope cancel.            "the first owner; the second has no such line"
    scope join.
    result ]
```

| | The owner cancels its scope | The owner is cancelled while it joins |
|---|---|---|
| The far child | is cancelled, runs its cleanup and settles | the same |
| `scope join` | waits for that and returns | waits for that and does not return |
| The owner | continues with the near result | runs its cleanup blocks and ends as cancelled |

A cancellation that an owner directs at its own scope ends at that scope: it is delivered to the
children and to nobody else. A cancellation of the owner reaches the children through the owner, and
ends both.

`near value` waits for the one child that the owner has chosen. Where the first result of any child will do,
the owner asks for the next child that has settled:

```smalltalk
TaskScope run: [ :scope |
    | result |
    scope keepSettled.       "before the first fork: the scope keeps what nextSettled has not answered"
    scope fork: [ self quoteFrom: #near ].
    scope fork: [ self quoteFrom: #far ].
    result := scope nextSettled value.
    scope cancel.
    scope join.
    result ]
```

The first to settle may have failed: `value` signals `NoResult` then, and the other child has been asked to
cancel. For a first success let each child handle its error and answer nil, and ask until one has a result
(the loop is in the class comment of `TaskScope`). Executable form: `testTheFirstResultOfAnyChild` of the
same class.

`scope cancel` waits for nothing. It is the join, or the end of the scope's body, that waits for the
children's cleanup.
