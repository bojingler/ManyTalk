# Example 31 — A handler chooses a named restart

Spec: §33.6 item 31, §5.5. Executable form:
`corpus/Examples-ProgrammingModel/Example31NamedRestart.class.st` (matrix row E-33.6-31). Run it with
`manytalk test --filter Example31`.

```smalltalk
rateFor: aName
	^ [ [ self open. rates at: aName ifAbsent: [ Error signal: 'no rate for ' , aName ] ]
		ensure: [ self close ] ]
			withRestart: #useValue
			report: 'Go on with a given rate'
			do: [ :value | value ]

total := [ names inject: 0 into: [ :sum :each | sum + (self rateFor: each) ] ]
	on: Error
	do: [ :missing | missing invokeRestart: #useValue with: 100 ]
```

The lookup knows *how* it could go on, with a value given to it. The handler around the whole sum
knows *what* the program wants. The restart joins the two:

1. The handler runs while the signal point is still there. `missing restarts` lists what it can choose,
   with the report texts.
2. `invokeRestart:with:` unwinds to the `withRestart:do:` expression. The `ensure:` block on the way
   closes the table.
3. The restart's block answers the value of that expression, and the sum goes on with the next name.

| The handler sends | The value is that of | The sum |
|---|---|---|
| `return: 100` | the whole `on:do:` expression | is given up |
| `invokeRestart: #useValue with: 100` | the `withRestart:do:` expression | goes on |
| `resume: 100` | the signal expression, for a resumable exception only | an `Error` refuses it |

A name that is not there signals `RestartSelectionError` at the point of call, with nothing unwound, so
a handler for several places asks `hasRestart:` first. A restart serves the process that established it:
a child, a callback of a parallel collection and an actor start without any (§5.5.6).
