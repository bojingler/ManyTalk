"Example 26 of spec §33.6: the transaction-order/access-authority counterexample of §20.13
(§20.13.1–20.13.3, §4.15.6, §4.16.3–4.16.5, §20.2; ADR-020 I.1, I.2, D.3, H.5; E-33.6-26). It
documents the counterexample whose conformance test is R-20.13.2-01's
(ConformanceAuthorityPlanTest), beside it and not in place of it.

§20.13.1's rule: 'Transaction order determines which tentative state may contribute. It does not
override the accepted authority plan.' Inside a transaction the callbacks of a
transaction-compatible collection are closed child transactions established in logical order —
C0 before C1 —, and an earlier child's outcome is established first. That order decides whose
tentative writes a later child sees (§20.2). It gives the earlier child no authority over a later
child's exclusively borrowed footprint.

The fixture, ExampleTwoSlotStorage new, is created outside the transaction: a shared storage of
two slots, the registered singleton footprints of its slots and the complete disjoint
plan granting slot 1 exclusively to C0 and slot 2 to C1. The body is §20.13.2's, the plan in
ManyTalk's one under: argument (ADR-013): the specification's snapshotting: #(storage) names an
immutable binding, which a callback captures by copy without a plan entry (ADR-012), so
borrowing: disjointPlan is the whole plan.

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

answers = #(#denied #updated), and after the commit (storage at: 2) = 99. Both grants are
accepted at the collection's admission, before either callback begins, and a member's grant
returns only at its establishment (ADR-020 I.6): C1's grant is active while C0 runs — in the
reference executor C0 runs first, in enumeration order, as §20.13.2 asks. C0's read of slot 2 is
denied because C1's exclusive grant is active, not because C0 follows C1 in transaction order:
it is an OwnershipError (another execution of the same transaction meeting a transaction-local
grant, ADR-020 I.1), which C0 handles inside its own child transaction, so C0 establishes success
with #denied. C1 writes 99 under its own grant; the outer commit publishes it. The answer does not
depend on the physical order: the test does not withhold C1's grant until C1 begins, which would
not test an all-at-once plan.

§20.13.3's scheduling qualification: in another permitted execution a grant may already have
returned before an otherwise authorized access is attempted, and the access is then checked against
the authority applicable at that moment. The counterexample shows that an earlier transaction
position is not authority; it does not demand an error once the conflicting grant has validly
ended. Inside the transaction the family's own grants return only at establishments, which follow
logical order, so the qualification shows the other way round (testAReturnedGrantNoLongerExcludes):
C0 writes slot 1 under its grant, which returns at C0's establishment, and C1, established after
it, reads slot 1 — admitted, C0's established write being what it reads (§20.2). An earlier child
meets a later child's active grant; a later child never meets an earlier one's (a callback run
ahead of its turn waits for it, ADR-020 J.3). Outside a transaction an ordinary callback's grants
return when it settles, and whether C0's read of slot 2 meets C1's grant there depends on the
schedule. A program that needs both callbacks to access the slot asks for an authority plan that
says so — explicit sequential lending of the slot (ExampleTwoSlotStorage >> sequentialPlan,
BorrowRequest sequential:): each callback holds it in turn, C1 only once C0's grant has returned at
C0's establishment (§4.16.5), so C0 reads the slot and C1 then writes it
(testSequentialLendingGivesEachChildTheSlotInTurn). See
docs/understand/programming-model/26-transaction-order-is-not-authority.md."
Class {
	#name : #Example26TransactionOrderIsNotAuthority,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example26TransactionOrderIsNotAuthority >> testTheLaterChildsGrantDeniesTheEarlierChild [
	<conforms: 'E-33.6-26'>
	| fixture storage disjointPlan answers |
	fixture := ExampleTwoSlotStorage new.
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

{ #category : #examples }
Example26TransactionOrderIsNotAuthority >> testAReturnedGrantNoLongerExcludes [
	<conforms: 'E-33.6-26'>
	| fixture storage disjointPlan answers |
	fixture := ExampleTwoSlotStorage new.
	storage := fixture storage.
	disjointPlan := fixture disjointPlan.
	"§20.13.3: an access is checked against the authority applicable when it is attempted. C0
	writes slot 1 under its grant, which returns at C0's establishment; C1, established after C0,
	then reads slot 1 — admitted, and C0's established write is what it reads."
	answers := Transaction atomic: [
		#(1 2)
			parallelCollect: [ :position :authority |
				position = 1
					ifTrue: [
						storage at: 1 put: 7.
						#written ]
					ifFalse: [
						[ storage at: 1 ]
							on: OwnershipError
							do: [ :failure | #denied ] ] ]
			under: disjointPlan ].
	self assert: answers = #(#written 7) asArray.
	self assert: (storage at: 1) = 7
]

{ #category : #examples }
Example26TransactionOrderIsNotAuthority >> testSequentialLendingGivesEachChildTheSlotInTurn [
	<conforms: 'E-33.6-26'>
	| fixture storage sequentialPlan answers |
	fixture := ExampleTwoSlotStorage new.
	storage := fixture storage.
	storage at: 2 put: 1.
	sequentialPlan := fixture sequentialPlan.
	"§20.13.3's remedy: slot 2 lent to each callback in turn. C0 holds it first and reads it; C1
	holds it once C0's grant has returned, and writes it."
	answers := Transaction atomic: [
		#(1 2)
			parallelCollect: [ :position :authority |
				position = 1
					ifTrue: [ storage at: 2 ]
					ifFalse: [
						storage at: 2 put: 99.
						#updated ] ]
			under: sequentialPlan ].
	self assert: answers = #(1 #updated) asArray.
	self assert: (storage at: 2) = 99
]
