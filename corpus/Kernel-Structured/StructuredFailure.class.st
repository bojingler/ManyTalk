"I am the aggregate failure of a structured operation (spec §27.6.4–27.6.6, §10.5, §11.6, §12.7;
ADR-018 D.5), the abstract root of ScopeFailure, CollectionFailure and ReductionFailure, which the
runtime instantiates when it delivers a failed outcome. I am an Error and not resumable.

- kind: the operation, #scope, #collect, #do, #collectTransfer, #fold, #fixedTree or
  #associative;
- failures: the retained child failures — FailureDescriptions, or minimal records packed into
  SmallIntegers where nothing could be described (category, reason << 8, flags << 16; §27.6.4)
  — ordered by position, at most K = 16: the earliest in aggregation order are kept however the
  failures arrive, the others only counted (§27.6.6); a scope's repeated joins share one Array;
- positions: each retained failure's position, parallel to failures (a fork's order in its
  scope, an input position, a fold position or a tree node in left-to-right postorder);
- operationFailures: the failures of the operation itself — its admission, an invocation's
  materialisation, a transfer collection's handoff — kept apart from child failures
  (Companion §4.5, §4.7);
- omitted: how many child failures were not retained;
- truncated: whether the aggregate is explicitly truncated: failures were omitted, or the
  delivered failure could not be allocated and the minimal failure the operation preallocated at
  admission is delivered instead, with no entries and the total count as omitted (row 7 of
  §27.6.10; every later delivery of that outcome delivers it again);
- cancellation: the cancellation incorporated by arbitration (§8.9: a failure is delivered over
  a cancellation, with the cancellation recorded) as a CancellationDescription, or nil.

A scope failure signalled at exit because the scope's body failed has that error as its cause
(§10.8). My layout is mt_core::layout::structured_failure."
Class {
	#name : #StructuredFailure,
	#superclass : #Error,
	#instVars : [ 'kind', 'failures', 'positions', 'operationFailures', 'omitted', 'truncated', 'cancellation' ],
	#category : 'Kernel-Structured'
}

{ #category : #accessing }
StructuredFailure >> kind [
	"The structured operation that failed (#scope, #collect, #do, #collectTransfer, #fold,
	#fixedTree or #associative)."
	^ kind
]

{ #category : #accessing }
StructuredFailure >> failures [
	"The retained child failures, ordered by position (at most 16, §27.6.6)."
	^ failures ifNil: [ #() ]
]

{ #category : #accessing }
StructuredFailure >> positions [
	"The position of each retained child failure, parallel to failures."
	^ positions ifNil: [ #() ]
]

{ #category : #accessing }
StructuredFailure >> operationFailures [
	"The failures of the operation itself, apart from its children's (Companion §4.5)."
	^ operationFailures ifNil: [ #() ]
]

{ #category : #accessing }
StructuredFailure >> omitted [
	"How many child failures were counted but not retained."
	^ omitted ifNil: [ 0 ]
]

{ #category : #testing }
StructuredFailure >> isTruncated [
	"Whether the aggregate is explicitly truncated (row 7 of §27.6.10)."
	^ truncated == true
]

{ #category : #accessing }
StructuredFailure >> cancellation [
	"The cancellation incorporated by arbitration (§8.9), or nil."
	^ cancellation
]
