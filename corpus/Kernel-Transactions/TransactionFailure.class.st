"I am the standardized failure of a transaction abort whose information is not reconstructed
typed (spec §19.8, §19.11.11; ADR-019 L.6): what the handlers outside Transaction atomic: receive
when the exception that crossed the abort boundary is delivered descriptively — its class has no
escape schema of its own (schemas are not inherited, §19.11.2), its schema declares descriptive
delivery, a field violated its kind (§19.11.6), an identity allocated in the aborted attempt was
in the payload, directly or embedded in a value (§19.5, §19.11.5), or a value of the attempt was
too large to copy out — or when reporting itself was exhausted (§27.6.4, §27.6.10 row 3). I never
masquerade as the original class (§19.11.7): no handler of that class receives me. The other case is
an exception that arrived typed and that nobody took: where its default action returns, the program
does not go on as if nothing had been lost, and the transaction's expression signals me with it as my
cause (§18.2). I retain no hidden reference (§19.8): nothing the aborted attempt allocated, no
rejected payload. I am an Error, and not resumable: resuming me signals TransactionBoundaryError
(§18.3).

- description: the FailureDescription the export produced (the tag, the explicitly converted
  payloads, isOmitted, isTruncated, the bounded causes), or nil under exhaustion;
- tag: the schema's tag or the original class name, as a Symbol;
- reason: #descriptive (the delivery is descriptive), #unsupported (a typed description whose
  schema names no class a reconstruction could establish), #defaultActionReturned (the other case:
  description is nil, and cause is the exception, so a program finds it with
  [ Transaction atomic: [ … ] ] on: TransactionFailure do: [ :e | e cause ]; where a future or a task
  hands me on, its outcome has it: failureDescription causes), #encodingExhaustion or
  #reconstructionExhaustion (reporting could not allocate, or a fault was injected), #stepLimit
  (the transaction reached a step limit of Transaction stepLimit:during:, ADR-019 B.12 as
  amended for ADR-T01 H3: no exception crossed; the tag is #StepLimitExceeded, a Symbol that
  names no class, the origin #error) or #allocationLimit (the same at a limit of Transaction
  allocationLimit:during:, with the tag #AllocationLimitExceeded);
- minimal: the packed minimal record of §27.6.4 under exhaustion (a SmallInteger), or nil;
- origin: #error when the exception that crossed was an Error, #nonError otherwise — decided by
  a class test, since extraction runs no method of the exception, isResumable included.

My messageText is the tag's name: the tag Symbol itself. The runtime creates me after the
rollback, below the boundary, and signals me at the atomic: send, with the tag of the process's
own allocation domain; under exhaustion it fills, without allocating, the instance the process
reserved at the transaction's entry (ADR-019 L.7) — armed before the rollback with the tag and
the origin — and spends the reservation. Unhandled, I end the process, as every Error does, whatever my
origin (§18.2). Up to 0.10.0 my default action answered nil for #nonError, and the transaction was lost
without a word.
My typed escape schema lets me cross later boundaries as myself — a future's result, another
transaction's abort: with the tag, the reason, the origin and the description of the first
crossing. My lapsedOffer is that of the last one (§19.12.11). The accessors are corpus choices; my layout is
mt_core::layout::transaction_failure.

Slice M5.0 declared me (ADR-019 A.2, well-known class 73); WS-X1.1 built the export, the
reconstruction and the reservation that instantiate me, my schema and my default action. WS-T1.3
lets every exception cross but a Warning or Notification that nobody forwards (L.1), so that non-Error
exceptions reach me; WS-X1.2 makes every read of shared storage the export makes the aborted
attempt's (L.3) — projected payloads, a region-0 exception's fields, the references they hold —:
its own tentative writes first, a reference into its discarded allocations making the delivery
descriptive, and a read that cannot be made consistent retrying the transaction instead of
delivering me. For TESSERA, slice tessera-hood-steplimit (ADR-T01 F row H3) delivers
the reserved instance when a step limit ends a transaction: reason #stepLimit, the packed minimal
record of reason code 7, no description (isStepLimit). A limit on what is allocated does the same with reason code 8
(isAllocationLimit)."
Class {
	#name : #TransactionFailure,
	#superclass : #Error,
	#instVars : [ 'description', 'tag', 'reason', 'minimal', 'origin' ],
	#escapeSchema : { #tag : #TransactionFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #description : #survivingReference, #tag : #immutableText, #reason : #immutableText, #minimal : #scalar, #origin : #immutableText }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Transactions'
}

{ #category : #constants }
TransactionFailure class >> reasons [
	"The reasons a TransactionFailure carries (ADR-019 L.6); the runtime names them by these
	Symbols, so it finds them interned and fills the reserved instance without allocating."
	^ #(#descriptive #unsupported #encodingExhaustion #reconstructionExhaustion #defaultActionReturned #stepLimit #allocationLimit)
]

{ #category : #constants }
TransactionFailure class >> stepLimitTag [
	"The tag of the failure a step limit's abort delivers (ADR-019 B.12 as amended for ADR-T01
	H3): a Symbol only, which names no class — unlike #ResourceExhausted, no typed
	reconstruction is expected for it —, named here so that the runtime finds it interned."
	^ #StepLimitExceeded
]

{ #category : #constants }
TransactionFailure class >> allocationLimitTag [
	"The tag of the failure that a limit on what is allocated delivers (ADR-019 B.12, 'a limit on what a run
	allocates'): a Symbol only, as stepLimitTag."
	^ #AllocationLimitExceeded
]

{ #category : #constants }
TransactionFailure class >> origins [
	"The origins a TransactionFailure carries (ADR-019 L.6)."
	^ #(#error #nonError)
]

{ #category : #accessing }
TransactionFailure >> description [
	"The FailureDescription of the exception that crossed; nil under exhaustion, and where that exception is my
	cause."
	^ description
]

{ #category : #accessing }
TransactionFailure >> tag [
	"The schema's tag or the original class name (a Symbol), or nil."
	^ tag
]

{ #category : #accessing }
TransactionFailure >> reason [
	"#descriptive, #unsupported, #defaultActionReturned, #encodingExhaustion, #reconstructionExhaustion, #stepLimit or #allocationLimit."
	^ reason
]

{ #category : #accessing }
TransactionFailure >> minimal [
	"The packed minimal record of §27.6.4 under exhaustion, or nil."
	^ minimal
]

{ #category : #accessing }
TransactionFailure >> origin [
	"#error when the exception that crossed was an Error, #nonError otherwise."
	^ origin
]

{ #category : #accessing }
TransactionFailure >> messageText [
	"The tag's name, which the runtime stores; for an instance the runtime did not fill, the tag
	or the class name. Exception >> messageText would fall back to description, which here names
	the FailureDescription."
	^ messageText ifNil: [ tag ifNil: [ self class name ] ]
]

{ #category : #testing }
TransactionFailure >> isDescriptive [
	"Always: a TransactionFailure is the descriptive delivery of an abort, never an instance of the
	original class (§19.11.7)."
	^ true
]

{ #category : #testing }
TransactionFailure >> isExhaustion [
	"Whether reporting was exhausted, so that only the minimal record and the tag survive."
	^ reason == #encodingExhaustion or: [ reason == #reconstructionExhaustion ]
]

{ #category : #testing }
TransactionFailure >> isAllocationLimit [
	"Whether the transaction ended at a limit of Transaction allocationLimit:during: (ADR-019 B.12, 'a limit on what a
	run allocates'): nothing crossed, everything was rolled back."
	^ reason == #allocationLimit
]

{ #category : #testing }
TransactionFailure >> isStepLimit [
	"Whether the transaction ended at a step limit of Transaction stepLimit:during: (ADR-019 B.12
	as amended for ADR-T01 H3): nothing crossed, everything was rolled back."
	^ reason == #stepLimit
]
