# Example 35 — Executing a transaction again with an answer

Spec: §33.6 item 35, §19.12.11. Executable form:
`corpus/Examples-ProgrammingModel/Example35AnsweredReexecution.class.st` (matrix row E-33.6-35). Run it with
`manytalk test --filter Example35`.

```smalltalk
payment := [
	destination deposit: 50.
	[ source withdraw: 50 ]
		withRestart: #useOverdraft
		offering: #()
		do: [ source balance: source balance - 50 ] ].

[ Transaction atomic: payment ]
	on: ExampleInsufficientFunds
	do: [ :failure | | plan |
		plan := failure lapsedOffer planChoosing: #useOverdraft.
		failure return: (Transaction atomic: payment answering: plan) ]
```

1. The withdrawal fails. The transaction is rolled back, the deposit with it, and the handler receives the
   failure.
2. `failure lapsedOffer` says which restarts were on offer. They have ended with the transaction, so none
   can be chosen any more; `restarts` and `includes:` tell what there was.
3. `planChoosing:` makes a plan of one of them. `planChoosing:with:` takes the arguments of a restart that
   has some.
4. The payment is executed again, under the plan. It comes to the same point, the plan chooses the
   overdraft that *this* execution offers, and the transaction commits.

**The second execution is a new one.** It reads what the accounts hold now. Money that has arrived in the
meantime makes the withdrawal succeed, and the plan is not needed; the second test shows it. A failure of
another class is not answered: the plan is for exactly the class of the failure it was made from.

A name that was not on offer signals `InvalidArgument`.
