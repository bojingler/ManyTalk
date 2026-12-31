# Example 41 — A handler for a scope failure, and a cancelled owner

Spec: §33.6 item 41, §8.9, §8.3. Executable form:
`corpus/Examples-ProgrammingModel/Example41ScopeFailureHandler.class.st` (matrix row E-33.6-41). Run
it with `manytalk test --filter Example41`.

```smalltalk
[ [ scope join ]
    on: ScopeFailure
    do: [ :failure | self recover ] ]
        ensure: [ self release ]
```

One owner runs twice. Its child fails both times, in its cleanup block and with the same exception:

| | The child's work ends | The owner is cancelled while it waits in `join` |
|---|---|---|
| The child | runs its cleanup, which fails | is cancelled by the join, runs its cleanup, which fails |
| `recover` | runs | does not run |
| The owner | goes on after the handler | ends as a failure that retains the cancellation |
| `release` | runs | runs |

Accepting a cancellation ends the handlers that the owner had established. The failure of the
child's cleanup replaces the outcome of the cancellation, not the cancellation itself. If the handler
ran, it would end a cancellation that no handler can suppress, and only because a cleanup block had
failed.

Work that must happen in both cases belongs in an `ensure:` block.
