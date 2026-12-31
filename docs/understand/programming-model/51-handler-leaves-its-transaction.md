# Example 51 — A handler that leaves the transaction it has entered

Spec: §33.6 item 51, §18.5 ("Handler completion from inside a transaction"), §18.4. Executable form:
`corpus/Examples-ProgrammingModel/Example51HandlerLeavesItsTransaction.class.st` (matrix row
E-33.6-51). Run it with `manytalk test --filter Example51`.

```smalltalk
[ self post: entry ] on: Error do: [ :busy |
    Transaction atomic: [
        ledger at: 1 put: #noted.
        busy return: #postponed ] ]          "discards the note"

[ self post: entry ] on: Error do: [ :busy |
    Transaction atomic: [ ledger at: 1 put: #noted ].
    busy return: #postponed ]                "keeps it"
```

Both answer `#postponed`. The handler was established outside the transaction, so completing the
exception inside the block leaves the transaction, and that abandons it:

| | Inside the transaction | After the transaction |
|---|---|---|
| `return:` | the value arrives, the writes are discarded | the value arrives, the writes are published |
| `retry` | the protected block runs again and does not find the writes | the protected block runs again and finds them |

`retryUsing:` and `resume:` follow `return:` and `retry`. **No error reports the discarded writes.** To
find such places in a program, look for `atomic:` and `atomicNested:` inside handler blocks.

## What to write

- Let the transaction complete, then complete the exception, as in the second form.
- Where the transaction computes the answer, pass its value on:
  `busy return: (Transaction atomic: [ … ])`.

## What still commits

A `^` out of the block is no completion of an exception. It leaves the transaction as a normal exit
does, and the writes are published (§18.4). The second test shows it.

A handler *within* the transaction completes its exception there and leaves nothing: only a handler
that was established outside the transaction is meant here.
