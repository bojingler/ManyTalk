"I am the standardized failure of a transaction abort whose information is not reconstructed
typed (spec §19.8, §19.11.11; ADR-019 L.6): what the handlers outside Transaction atomic: receive
when the exception that crossed the abort boundary is delivered descriptively — its class has no
escape schema of its own (schemas are not inherited, §19.11.2), a field violated its kind
(§19.11.6), an identity allocated in the aborted attempt was embedded in the payload (§19.11.5) —
or when reporting itself was exhausted (§27.6.4, §27.6.10 row 3). I never masquerade as the
original class (§19.11.7) and retain no hidden reference (§19.8). I am an Error, not resumable.

- description: the FailureDescription the export produced (the tag, the explicitly converted
  payloads, isOmitted, isTruncated, the bounded causes), or nil under exhaustion;
- tag: the schema's tag or the original class name, as a Symbol;
- reason: #descriptive, #unsupported, #encodingExhaustion or #reconstructionExhaustion;
- minimal: the packed minimal record under exhaustion, or nil;
- origin: #error when the exception that crossed was an Error, #nonError otherwise.

My messageText is the tag's name. The runtime fills a fresh instance after the rollback, or —
when the export cannot allocate — the one the process reserved at the transaction's entry,
without allocating (L.7). The accessors are corpus choices; my layout is
mt_core::layout::transaction_failure.

Slice M5.0 declares me (ADR-019 A.2, well-known class 73); WS-X1.1 builds the export, the
reconstruction and the reservation that instantiate me, my escape schema, through which I cross
later boundaries as myself, and my default action, which ends the process for #error and answers
nil for #nonError, as the original would have unhandled outside a transaction (L.6)."
Class {
	#name : #TransactionFailure,
	#superclass : #Error,
	#instVars : [ 'description', 'tag', 'reason', 'minimal', 'origin' ],
	#category : 'Kernel-Transactions'
}

{ #category : #accessing }
TransactionFailure >> description [
	"The FailureDescription of the exception that crossed, or nil under exhaustion."
	^ description
]

{ #category : #accessing }
TransactionFailure >> tag [
	"The schema's tag or the original class name (a Symbol), or nil."
	^ tag
]

{ #category : #accessing }
TransactionFailure >> reason [
	"#descriptive, #unsupported, #encodingExhaustion or #reconstructionExhaustion."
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

{ #category : #testing }
TransactionFailure >> isDescriptive [
	"Always: a TransactionFailure is the descriptive delivery of an abort, never an instance of the
	original class (§19.11.7)."
	^ true
]
