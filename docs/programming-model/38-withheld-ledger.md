# Example 38 — The handler gets the ledger, the summary of the offer does not

Spec: §33.6 item 38, §19.12.3. Executable form:
`corpus/Examples-ProgrammingModel/Example38WithheldLedger.class.st` (matrix row E-33.6-38), with the
exception `ExampleUncoveredPosting`. Run it with `manytalk test --filter Example38`.

```smalltalk
#escapeSchema : {
	#tag : #ExampleUncoveredPosting,
	#delivery : #typed,
	#fields : { #messageText : #immutableText, #ledger : #survivingReference, #missing : #scalar },
	#summary : { #ledger : #absent }
}
```

```smalltalk
[ self post: 30 to: ledger ]
	on: ExampleUncoveredPosting
	do: [ :failure |
		failure ledger at: #balance put: (failure ledger at: #balance) + failure missing.
		monitor report: failure lapsedOffer ]
```

`post:to:` runs a transaction that offers a restart. Its failure is described twice:

| | The failure | The summary in its offer |
|---|---|---|
| For | the process that handles it | every process |
| `ledger` | the ledger itself: the handler's process owns it, and it is older than the transaction | withheld |
| `missing` | 10 | 10 |
| Class | an `ExampleUncoveredPosting` | `summary exceptionClass` |
| Goes to another process | no, it has the ledger | yes |

The summary keeps what tells and leaves out what permits: numbers, texts, values, classes, process
identities and the descriptors of regions and transfer units stay; an object of a process, shared
storage, an actor, a future, a safe callable or a cancellation capability does not. A `BorrowRequest` or
an `AllocationRequest` does not either: it describes an operation that somebody intended.

**What stands in its place** is declared in the schema, field by field:

| `#summary` says | The field in the summary | `summary withheld` |
|---|---|---|
| `#ledger : #absent` | `nil` | names it |
| `#ledger : #typeTag` | the name of the object's class | names it |
| nothing | the summary has no field at all (`isFallback`), only class, tag, text and `reason` | is empty |

In all three cases the restarts are on offer and the failure itself is complete. A class without an
escape schema makes an offer, too; its summary is a fallback.

**In this version** the descriptor of a range or a subregion counts as an object of its process, because it
holds the object that it covers: a summary leaves it out as it does the ledger. The descriptor of a whole
region stays.
