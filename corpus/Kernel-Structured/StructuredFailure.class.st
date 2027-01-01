"I am the aggregate failure of a structured operation (spec §27.6.4–27.6.6, §10.5, §11.6, §12.7;
ADR-018 D.5), the abstract root of ScopeFailure, CollectionFailure and ReductionFailure, which the
runtime instantiates when it delivers a failed outcome. I am an Error and not resumable.

- kind: the operation, #scope, #collect, #do, #collectTransfer, #fixedTree or #associative;
- failures: the retained child failures as FailureDescriptions — a minimal record, where
  nothing could be described (§27.6.4), as a #minimal one answering its reason and origin, as a
  Future's observation presents it — ordered by position, at most K = 16: the earliest in
  aggregation order are kept however the failures arrive, the others only counted (§27.6.6); a
  scope's repeated joins share one Array;
- positions: each retained failure's position, parallel to failures, 1-based as at: — the n-th
  fork of the scope, input position n of the receiver, or the n-th node of the tree in
  left-to-right postorder;
- operationFailures: the failures of the operation itself — its admission, an invocation's
  materialisation, a transfer collection's handoff — as #minimal FailureDescriptions (their
  reason #applicationExhaustion or #resultAssemblyExhaustion), kept apart from child failures
  (Companion §4.5, §4.7);
- omitted: how many child failures were not retained;
- truncated: whether the aggregate is explicitly truncated: failures were omitted, or the
  delivered failure could not be allocated and the minimal failure the operation preallocated at
  admission is delivered instead, with no entries and the total count as omitted (row 7 of
  §27.6.10; every later delivery of that outcome delivers it again);
- cancellation: the cancellation incorporated by arbitration (§8.9: a failure is delivered over
  a cancellation, with the cancellation recorded) as a CancellationDescription, or nil — row
  7's stand-in too, with the description preallocated beside it.

messageText tells how many children failed, and the class and the text of the first one's failure, or
those of the error of a scope's body; for a parallel collection or reduction also why its answer plan,
where it has an entry for that exception, did not answer (§19.12.6). outline is the text without the first failure.

A scope failure signalled at exit because the scope's body failed has that error as its cause
(§10.8), and may hold a description of it (ScopeFailure >> bodyFailure; bodyFailure is true where there was
no memory for one, false where a program has given me another cause). My layout is mt_core::layout::structured_failure."
Class {
	#name : #StructuredFailure,
	#superclass : #Error,
	#instVars : [ 'kind', 'failures', 'positions', 'operationFailures', 'omitted', 'truncated', 'cancellation', 'bodyFailure' ],
	#category : 'Kernel-Structured'
}

{ #category : #accessing }
StructuredFailure >> cause: anException [
	"A cause that a program gives me is not the failure of a scope's body. What the runtime has kept of that, and its
	offer, speaks for another exception, and goes."
	bodyFailure := false.
	super cause: anException
]

{ #category : #accessing }
StructuredFailure >> kind [
	"The structured operation that failed (#scope, #collect, #do, #collectTransfer, #fixedTree
	or #associative)."
	^ kind
]

{ #category : #accessing }
StructuredFailure >> outline [
	"What failed and how many, without the first failure, which messageText tells of too: for a reader that
	tells of all of them (SUnit). The text itself where a program made me, with one of its own."
	| noun |
	kind isNil ifTrue: [ ^ self messageText asString ].
	noun := kind == #scope
		ifTrue: [ 'task scope' ]
		ifFalse: [ (#(#fixedTree #associative) includes: kind) ifTrue: [ 'parallel reduction' ] ifFalse: [ 'parallel collection' ] ].
	^ 'the ' , noun , ' failed: ' , ((cause isNil or: [ bodyFailure == false ])
		ifTrue: [
			(self failures size + self omitted) printString , ' child failure(s), ' , self operationFailures size printString
				, ' operation failure(s)' ]
		ifFalse: [ cause class name asString ])
]

{ #category : #accessing }
StructuredFailure >> failures [
	"The retained child failures as FailureDescriptions (a minimal record as a #minimal one),
	ordered by position (at most 16, §27.6.6)."
	^ failures ifNil: [ Array new: 0 ]
]

{ #category : #accessing }
StructuredFailure >> positions [
	"The 1-based position of each retained child failure, parallel to failures: the n-th fork,
	input n, the n-th tree node in left-to-right postorder."
	^ positions ifNil: [ Array new: 0 ]
]

{ #category : #accessing }
StructuredFailure >> operationFailures [
	"The failures of the operation itself, apart from its children's (Companion §4.5), as
	#minimal FailureDescriptions naming their reason (§27.6.4)."
	^ operationFailures ifNil: [ Array new: 0 ]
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
