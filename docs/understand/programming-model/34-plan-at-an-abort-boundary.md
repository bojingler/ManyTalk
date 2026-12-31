# Example 34 — A plan keeps a transaction

Spec: §33.6 item 34, §19.12.7. Executable form:
`corpus/Examples-ProgrammingModel/Example34PlanAtAnAbortBoundary.class.st` (matrix row E-33.6-34). Run it
with `manytalk test --filter Example34`.

```smalltalk
Transaction
	atomic: [
		order do: [ :item |
			[ self take: item from: stock ] withRestart: #skipItem offering: #() do: [ nil ] ].
		#posted ]
	answering: (AnswerPlan on: Error choose: #skipItem with: #())
```

An item that is out signals an `Error`, for which the transaction has no handler. Who can still choose
`#skipItem`?

| | When it is asked | `#skipItem` |
|---|---|---|
| A handler inside the transaction (example 36) | at the signal | can be chosen |
| **The plan of the transaction** | at the boundary, before anything is undone | can be chosen |
| A handler around the transaction | after the rollback | is gone |

The plan is for the caller who knows what to do and does not write the code of the transaction. Its choice
runs inside the transaction, at the signal. The order goes on with the next item, and what it took is
published.

The restart takes nothing, and still says so: `offering: #()` is its consent to be chosen from outside. One
from `withRestart:do:` is not on offer to a plan, and the transaction fails as if it were not there.

## How often

An entry applies once in a transaction unless it says more: `times: 2`. When the entry is used up, the next
missing item leaves the transaction as it would without a plan, and nothing of the order is taken. Each
transaction counts anew, and so does each attempt of one that is repeated after a conflict.
