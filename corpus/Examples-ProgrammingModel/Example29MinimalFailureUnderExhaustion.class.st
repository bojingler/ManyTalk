"Example 29 of spec §33.6: minimal safe failure delivery and authority return under allocator
exhaustion (§27.6.1, §27.6.4–27.6.8, §4.16.2, §4.21.8, §10.5; ADR-018 C.6, D.3–D.5, row 3 of
§27.6.10's injection points).

A child grows the owner's graph under an allocation lease whose tree may allocate a bounded
number of words (withQuota:, ADR-018 C.6, the one quota protocol M4 provides): it installs
three nodes into slots the owner lent it, then asks for a node too large for what is left. The
allocation is refused and charges nothing; the child receives ResourceExhausted — an ordinary
exception of the allocating process, never a fatal error (§27.6.1) — and fails with it. To
describe that failure the runtime's trusted encoder allocates a FailureDescription (a Reporting
allocation, §27.6.4), and this example denies that allocation too, through the fault hook of a
development binary (RuntimeFaultInjection, cargo feature fault-injection). Exhaustion while
reporting a failure must not lose the failure, block settlement or keep authority:

- the scope still records the child's failure and the join delivers a ScopeFailure whose entry
  is the minimal safe record of §27.6.4 — a #minimal FailureDescription answering its reason,
  #encodingExhaustion, and its origin, the child's pid, with no message or class (§27.6.4: the
  minimal record is fixed-size, so recording it cannot fail for want of memory);
- the child's lease and borrow have returned before the outcome is delivered (§4.16.2, ADR-018
  D.3): the lease count is back where it was when the join's ScopeFailure is handled;
- the nodes the child installed stay in the owner's graph, and the owner reaches them after the
  return (§4.21.8: failure rolls nothing back).

This example is row 3's ordinary half. Its transactional halves are conformance tests, not
examples (Conformance-Exhaustion's ConformanceTransactionExhaustionTest, X-27.6.10-03 and
F-34.3-184): the export of a failure crossing Transaction atomic:'s abort boundary under
exhaustion is stage 5's (ADR-019 L.7), and a closed child transaction's — an atomicNested:
layer's, whose reservation is delivered in the enclosing attempt, and a transaction-compatible
collection's member's, whose aggregate entry is a minimal record while its contribution is
discarded and its grants return — is stage 6's, the legs M6 added (ADR-020 F.5, F.6, R.3).
Without the cargo feature the test skips before its scope opens, so nothing is admitted in an
image that cannot inject. See
docs/understand/programming-model/29-minimal-failure-under-exhaustion.md."
Class {
	#name : #Example29MinimalFailureUnderExhaustion,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example29MinimalFailureUnderExhaustion >> testMinimalFailureAndAuthorityReturnUnderExhaustion [
	<conforms: 'E-33.6-29'>
	| region parent slots leases log var failure fired entry |
	(RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ ^ self skip: 'needs feature fault-injection' ].
	region := OwnedRegion create.
	parent := region allocateDuring: [ ExampleGraphNode payload: #parent slots: 3 ].
	slots := region registerRangeOf: parent from: 1 length: 3.
	leases := RuntimeDiagnostics ledgerCounts at: 11.
	log := SharedStorage size: 4 initial: nil.
	failure := nil.
	fired := RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [
		failure := TaskScope run: [ :scope |
			scope
				fork: [ :authority |
					(authority allocationNamed: #growth) allocateDuring: [
						1 to: 3 do: [ :i | parent childAt: i put: (ExampleGraphNode payload: i slots: 0) ].
						log at: 1 put: #installed.
						"Far more than the quota leaves: ResourceExhausted, unhandled."
						ExampleGraphNode payload: #tooLarge slots: 10000 ] ]
				under: (BorrowRequest exclusive: slots) , ((AllocationRequest into: region named: #growth) withQuota: 200).
			[ scope join. nil ]
				on: ScopeFailure
				do: [ :e |
					log at: 2 put: (RuntimeDiagnostics ledgerCounts at: 11).
					e return: e ] ] ].
	self assert: fired.
	self assert: #installed equals: (log at: 1).
	"The scope delivered the child's failure as the minimal safe record."
	self assert: (failure isKindOf: ScopeFailure).
	self assert: #(1) asArray equals: failure positions.
	entry := failure failures first.
	self assert: entry isMinimal.
	self assert: #encodingExhaustion equals: entry reason.
	self assert: entry origin isInteger.
	self assert: entry className isNil.
	self assert: entry messageText isNil.
	"Authority had returned before the delivery: no lease of the child was left."
	self assert: leases equals: (log at: 2).
	"Nothing was rolled back: the owner reaches the three nodes the child installed."
	self assert: #(#parent 1 2 3) asArray equals: parent payloads
]
