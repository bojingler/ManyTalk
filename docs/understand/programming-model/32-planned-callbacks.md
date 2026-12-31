# Example 32 — A plan answers the callbacks that fail

Spec: §33.6 item 32, §19.12.6. Executable form:
`corpus/Examples-ProgrammingModel/Example32PlannedCallbacks.class.st` (matrix row E-33.6-32). Run it with
`manytalk test --filter Example32`.

```smalltalk
amountIn: aLine
	^ [ (aLine notEmpty and: [ aLine allSatisfy: [ :each | each isDigit ] ])
			ifFalse: [ Error signal: 'no amount: ' , aLine ].
		aLine asInteger ]
			withRestart: #useValue
			offering: { #replacement -> #scalar }
			do: [ :replacement | replacement ]

amounts := lines
	parallelCollect: [ :line | Example32PlannedCallbacks amountIn: line ]
	answering: (AnswerPlan on: Error choose: #useValue with: { 0 })
```

Each line is read in a process of its own. No handler of the program stands there, so nobody could
choose `#useValue`. The plan is that choice, made in advance and sent along as data:

1. A line that is no amount signals an `Error`. The callback has no handler for it.
2. Before the callback fails, its plan is asked. The entry selects `Error`, and `#useValue` is on offer.
3. The restart's block runs in the callback, at the signal, with 0. The callback completes.

| | With the plan | Without it |
|---|---|---|
| The bad line | has the amount 0 | fails its callback |
| The other lines | go on | are cancelled where they still run |
| The program | has an `Array` with an amount for each line | receives a `CollectionFailure` |

## What to write

- `offering:` says what the restart's block takes, and is its consent to be chosen from outside. A restart
  from `withRestart:do:` serves the handlers of its own process and is not on offer.
- An entry applies once in each callback. `times:` allows more.
- Entries are joined with a comma, and the first that fits applies. Put a subclass before its superclass.

`parallelDo:`, the reductions, `futureAnswering:`, `Task execute:answering:` and `fork:answering:` take a
plan in the same way.
