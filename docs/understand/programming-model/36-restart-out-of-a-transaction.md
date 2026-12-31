# Example 36 — A restart chosen from inside a transaction abandons it

Spec: §33.6 item 36, §18.5. Executable form:
`corpus/Examples-ProgrammingModel/Example36RestartOutOfATransaction.class.st` (matrix row E-33.6-36). Run
it with `manytalk test --filter Example36`.

```smalltalk
post: anOrder from: aStock optional: items
	^ [ Transaction atomic: [
		[ anOrder do: [ :item |
			[ self take: item from: aStock ] withRestart: #skipItem do: [ nil ] ].
		#posted ]
			on: Error
			do: [ :missing |
				(items anySatisfy: [ :each | missing messageText beginsWith: each ])
					ifTrue: [ missing invokeRestart: #skipItem ]
					ifFalse: [ missing invokeRestart: #refuseOrder with: missing messageText ] ] ] ]
		withRestart: #refuseOrder
		do: [ :reason | reason ]
```

An order is posted as a whole or not at all. Its handler runs inside the transaction and has two
recoveries to choose from ([Example 31](31-named-restart.md) shows restarts without a transaction):

| The handler chooses | The restart was established | Effect |
|---|---|---|
| `#skipItem` | inside the transaction | ordinary control flow: the order goes on with the next item, and what was taken stays taken |
| `#refuseOrder` | outside it | the transaction is abandoned: the items are back in the stock before the restart's block runs, and nothing was published |

`missing restarts` tells the two apart before anything is chosen: `abandonsTransaction` answers `false`
for the first and `true` for the second.

**What goes along.** The arguments must be able to leave the transaction. The reason, a String made inside,
arrives as a copy. An object that is older than the transaction arrives as itself, in the state it had
before. A block made inside arrives as a new block: a temporary of the transaction's block has the value
it had at the choice, and a variable from outside the value that the rollback leaves in it. Any other
object that the transaction made cannot leave, nor can a block that uses one: the choice signals
`TransactionBoundaryError` where it is sent, nothing is unwound, and the handler can choose otherwise.

**On the way out** the `ensure:` blocks of the transaction run on its tentative state. A `^` in one of them
does not save the transaction. An error that one of them does not handle takes the place of the choice: the
transaction is abandoned with that error, and the handlers outside receive it.

**Compare**

- A `^` out of `atomic:` commits what was done so far. A restart outside abandons it.
- A handler that stands outside the transaction receives the error after the transaction has been
  discarded. It can still choose `#refuseOrder`, but `#skipItem` is gone.
- A program that wants to keep the work lets the transaction complete and decides afterwards.
