# Example 16 — A domain-specific exception retaining its class and supported payload through typed reconstruction

Spec: §33.6 item 16, §18.1–18.3, §19.3–19.4, §19.9, §19.11.1–19.11.8. Executable form:
`corpus/Examples-ProgrammingModel/Example16DomainExceptionKeepsItsClass.class.st` (matrix row
E-33.6-16), with the fixtures `ExampleInsufficientFunds`, `ExampleAccount` and `ExampleMoney`.
Run it with `manytalk test --filter Example16`.

## A transfer that fails half way

A transfer between two accounts is one transaction. It deposits first and withdraws second, so a
withdrawal that fails leaves a half-done transfer inside the attempt:

```smalltalk
ExampleAccount class >> transfer: aMoney from: aSource to: aDestination [
    ^ Transaction atomic: [
        aDestination deposit: aMoney.
        aSource withdraw: aMoney.
        aMoney ]
]

ExampleAccount >> withdraw: aMoney [
    balance < aMoney ifTrue: [
        ^ (ExampleInsufficientFunds account: self requested: aMoney available: balance)
            signal: 'insufficient funds' ].
    balance := balance - aMoney
]
```

`ExampleInsufficientFunds` is the application's own exception class. Its escape schema — data in
the class header, not code — asks for typed reconstruction and names what may leave a failed
transaction (§19.11.1, §19.11.4):

```smalltalk
#escapeSchema : { #tag : #ExampleInsufficientFunds, #delivery : #typed,
    #fields : { #messageText : #immutableText, #account : #survivingReference,
                #requested : #completedValue, #available : #completedValue },
    #omitting : { #signalContext : nil } }
```

## What the caller receives

```smalltalk
caught := [ ExampleAccount transfer: (self chf: 150) from: checking to: savings ]
    on: ExampleInsufficientFunds
    do: [ :e | e return: e ].

caught class.            "ExampleInsufficientFunds"
caught requested.        "150 CHF"
caught available.        "100 CHF"
caught shortfall.        "50 CHF"
caught account == checking.   "true"
savings balance.         "0 CHF — the deposit is undone"
```

No handler inside the transaction accepts the exception, so it crosses the abort boundary
(§18.1). The runtime intercepts it before any handler outside runs, even before a handler's
selection predicate (§18.2), and then, in order: extracts the fields the schema declares through
trusted reads — no accessor, printer, `=` or constructor of the exception runs (§19.11.5) —,
discards the attempt, which undoes the deposit (§16.2), and only then reconstructs the failure in
the receiving domain and signals it at the `atomic:` send (§18.2 steps 5–8). The handler outside
never sees the attempt's tentative state.

The reconstruction is typed (§19.11.8): a fresh instance of `ExampleInsufficientFunds`, which the
ordinary class-based handler selects. It carries exactly what the schema declares:

- **the message text** (`#immutableText`);
- **the two amounts** (`#completedValue`): `ExampleMoney` values the attempt computed, copied out
  of the discarded attempt with their whole representation (§19.3). A value has no identity
  (§1.1), so the copy is the value;
- **the account** (`#survivingReference`): an identity object that existed before the transaction
  and belongs to the receiving domain survives with its identity (§19.4). What survives is the
  object, not a snapshot — its balance is the restored one, `100 CHF`, not what the attempt saw.

`shortfall` is an ordinary method of the class and works on the reconstruction as on the original:
the schema decides which state crosses, application methods stay ordinary behaviour (§19.11.8).

## What it is not

- **Not resumable.** There is no signal point to return to — it lay in the discarded attempt — so
  `resume:` signals `TransactionBoundaryError` (§18.3).
- **Not the original.** The original exception was an object of the attempt and left with it
  (§19.5); the reconstruction is a fresh allocation of the receiving domain (§19.9), signalled
  there: its signal context is the `atomic:` send.
- **Nothing more than declared.** A field the schema does not declare does not cross; example 17
  shows an explicit omission, example 18 a payload the boundary refuses, example 19 a delivery that
  is descriptive on purpose.

## Recovering from the payload

Because the payload arrives typed, a handler can act on it. The second test retries with what was
available, from the account the failure names:

```smalltalk
[ ExampleAccount transfer: (self chf: 150) from: checking to: savings ]
    on: ExampleInsufficientFunds
    do: [ :e | e retryUsing: [ ExampleAccount transfer: e available from: e account to: savings ] ]
"100 CHF moved"
```

## Why this matters

A failure is part of a module's interface. With a typed schema the module keeps its exception
classes as that interface across transactions: callers handle `ExampleInsufficientFunds`, not a
generic error with a string to parse, while the boundary still guarantees that nothing of the
aborted attempt — no tentative state, no discarded object, no continuation — reaches them.
