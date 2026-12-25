# Example 37 — A local restart hides an offered one of the same name

Spec: §33.6 item 37, §19.12.2, §19.12.3. Executable form:
`corpus/Examples-ProgrammingModel/Example37HiddenOffer.class.st` (matrix row E-33.6-37). Run it with
`manytalk test --filter Example37`.

```smalltalk
read: aText scale: scale
	^ Transaction atomic: [
		[ | entry |
		entry := [ aText isEmpty ifTrue: [ Error signal: 'nothing to read' ]. aText asNumber ]
			withRestart: #useValue
			do: [ :given | given * scale ].
		entry < 0 ifTrue: [ Error signal: 'a negative amount' ].
		entry ]
			withRestart: #useValue
			offering: { #amount -> #scalar }
			report: 'Use another amount'
			do: [ :amount | amount ] ]
```

A restart established with `withRestart:offering:do:` may be **offered**: when a failure leaves its
transaction or its process, the failure tells the receiver what could have been chosen
(`failure lapsedOffer`). A restart of `withRestart:do:` is local and is never on offer.

Here both kinds have one name.

| The failure | `#useValue` at that point | `failure lapsedOffer` |
|---|---|---|
| `nothing to read`, while the text is read | the inner restart, which is local | `nil`: nothing is on offer |
| `a negative amount`, after the reading | the outer restart | lists `#useValue` with its report and parameter |

**Why the name is not offered in the first case.** At the signal point the name means the inner restart:
it scales what it is given. Whoever chooses `#useValue` from outside means the outer one, which takes an
amount as it is. To offer the name would confuse the two, so an offer lists a name only when a handler
inside would reach the offered restart by it.

**What to write.** A restart that is to be on offer all the time gets a name that no inner code uses.

**What an offer is good for.** It describes: the names, the reports, the parameters with their kinds,
and a summary of the failure ([Example 38](38-withheld-ledger.md)). The transaction has been rolled back
and its restarts have ended with it. Invoking `#useValue` through the failure signals
`TransactionBoundaryError`, unless the receiver has established a restart of that name itself; then that
one is chosen.

The restart of a resumable signal, `#resume`, is offered when the escape schema of the exception's class
names the kind of the value: `#resumption : #scalar`. Otherwise it is local, and hides the name like any
local restart.
