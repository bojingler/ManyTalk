# Example 56 — `outer` and `pass` in a transaction with a plan

Spec: §33.6 item 56, §18.5 ("The offer point of a forwarded exception"), §19.12.4. Executable form:
`corpus/Examples-ProgrammingModel/Example56OuterAndPassUnderAPlan.class.st` (matrix row E-33.6-56). Run it
with `manytalk test --filter Example56`.

```smalltalk
[ ExampleMissingValue signal ]
	on: ExampleMissingValue
	do: [ :missing |
		Transaction
			atomic: [ shared at: 1 put: missing outer ]     "or: missing pass"
			answering: (AnswerPlan on: ExampleMissingValue choose: #resume with: { 0 }) ]
```

The handler stands outside the transaction and enters it. Inside, it hands the exception on:

| | `outer` | `pass` |
|---|---|---|
| What it is | a signal of its own, raised at the `outer` expression | the first signal, which goes on |
| Raised | inside the transaction | before the transaction |
| The plan | is asked, and answers 0 | has nothing to answer |
| The transaction | goes on with `shared at: 1 put: 0` and commits | is discarded |
| The handlers outside | are not asked | receive the exception, with no offer |

`outer` asks and can be answered where it stands. `pass` does not come back. Example 50 shows the same
difference without a transaction.

## What the plan needs

- The exception has to be resumable, and its escape schema has to say what it can be resumed with:
  `#resumption : #scalar` in `ExampleMissingValue`. Without that, `#resume` is there for handlers only.
- For an exception that cannot be resumed, `outer` is `pass`, and the plan is not asked.
- It has to be a failure where nobody handles it, as an `Error` is. A `Notification` or a `Warning` goes on
  with its default action, `outer` has the value of that action, and the plan is not asked (§18.1).

Without a plan, both forms discard the transaction.
