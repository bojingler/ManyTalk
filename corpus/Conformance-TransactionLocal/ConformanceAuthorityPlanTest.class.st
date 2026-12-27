"§20.13.2's required executable counterexample (R-20.13.2-01; spec §20.13, §4.15.6, §4.16.3;
ADR-020 I.1, I.2, D.3, R.1–R.2): transaction order does not override the accepted disjoint plan.
The fixture — two shared reference slots, registered singleton footprints for them and the
complete disjoint plan — is ConformanceAuthorityPlanFixture's, created outside the transaction;
the body is §20.13.2's verbatim but for the plan's one under: argument (ADR-013). The two slots are
those of an Array in a shared region: a SharedStorage lends only as a whole, so the test shows the
row's rule and not yet the row, a known deviation (#'lending a part of a shared storage'). It runs under
both executors: the answer does not depend on the physical order (ADR-020 R.2), and the reference
executor runs C0 before C1 in enumeration order, as §20.13.2 asks.

Written by WS-D6's round 1; the test skipped until WS-F4.1 (transaction-compatible collections) and
WS-A10.2 (their plans' grants inside attempts, all accepted at admission) had merged, and runs
since."
Class {
	#name : #ConformanceAuthorityPlanTest,
	#superclass : #ConformanceTransactionLocalCase,
	#category : 'Conformance-TransactionLocal'
}

{ #category : #tests }
ConformanceAuthorityPlanTest >> testTransactionOrderDoesNotOverrideTheAcceptedPlan [
	<conforms: 'F-34.3-254'>
	| fixture storage disjointPlan answers |
	"§20.13.2 'Required executable counterexample' (§20.13.1: 'Transaction order determines which
	tentative state may contribute. It does not override the accepted authority plan.'; ADR-020
	I.2): both grants are accepted at the collection's admission, before either callback begins.
	C0's read of slot 2 meets C1's active exclusive grant — not because C0 precedes C1 — and is
	OwnershipError, which C0 handles within its child transaction and answers #denied; C1 writes 99
	into slot 2 and answers #updated; the outer commit publishes it. C0's denial is decided by C1's
	grant, active in C0's entry state, so its verdict entry holds at C0's establishment (D35,
	question 10; ADR-020 D.3)."
	fixture := ConformanceAuthorityPlanFixture new.
	storage := fixture storage.
	disjointPlan := fixture disjointPlan.
	answers := Transaction atomic: [
		#(1 2)
			parallelCollect: [ :position :authority |
				position = 1
					ifTrue: [
						[ storage at: 2.
						  #unexpectedAccess ]
							on: OwnershipError
							do: [ :failure | #denied ] ]
					ifFalse: [
						storage at: 2 put: 99.
						#updated ] ]
			under: disjointPlan ].
	self assert: answers = #(#denied #updated) asArray.
	self assert: (storage at: 2) = 99
]
