# Example 26 — The transaction-order/access-authority counterexample in §20.13

Spec: §33.6 item 26, §20.13.1–20.13.3, §4.15.6, §4.16.3–4.16.5, §20.2. Executable form:
`corpus/Examples-ProgrammingModel/Example26TransactionOrderIsNotAuthority.class.st` (matrix row
E-33.6-26), with the fixture `ExampleTwoSlotStorage`: three tests, the counterexample, the
scheduling qualification and the remedy. Run it with `manytalk test --filter Example26`.
The conformance test of the same counterexample is `Conformance-TransactionLocal.ConformanceAuthorityPlanTest`;
the example sits beside it. Both take the two slots of an Array in a shared region, since a `SharedStorage` can be
lent only as a whole so far: row R-20.13.2-01 waits for that (`docs/conformance.md`, "The known deviations").

## The rule

> Transaction order determines which tentative state may contribute. It does not override the
> accepted authority plan. (§20.13.1)

Inside a transaction the callbacks of a transaction-compatible collection are closed child
transactions established in logical order: C0's outcome before C1's. That order decides whose
tentative writes a later child sees — C1 sees C0's established writes, never the reverse (§20.2).
It gives an earlier child no authority over a later child's exclusively borrowed footprint, even
when the children run one after another, the earlier one must be established first, both belong
to one transaction and both hold references to the same shared storage.

## The fixture

`ExampleTwoSlotStorage new` creates, outside any transaction, what §20.13.2 lists:

- `storage`: the read-write shared reference to a `SharedStorage` of two slots, read and written
  with `at:` and `at:put:`, one shared access each (§4.14.3);
- `slotFootprints`: the registered singleton footprints of slots 1 and 2, by the storage's control
  (`registerDisjointRanges:`, §4.14.1);
- `disjointPlan`: the complete disjoint plan, `BorrowRequest exclusiveEach: slotFootprints` — slot
  1 exclusively to C0, slot 2 exclusively to C1.

```smalltalk
control := SharedStorage managedSize: 2 initial: nil.
storage := control readWrite.
slotFootprints := control registerDisjointRanges: #( #(1 1) #(2 1) ).      "first slot, length"
disjointPlan := BorrowRequest exclusiveEach: slotFootprints.
```

The conformance test has a fixture of its own, `ConformanceAuthorityPlanFixture`, built the same way:
the example depends on no conformance package.

## The counterexample

§20.13.2's body, with the plan as ManyTalk's one `under:` argument (ADR-013). The specification
writes `snapshotting: #(storage) borrowing: disjointPlan`; `storage` is an immutable binding,
which a callback captures by copy without a plan entry (ADR-012), so `manytalk lint` would report
`#(storage)` as redundant and the borrow is the whole plan:

```smalltalk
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
answers = { #denied. #updated }.     "true"
(storage at: 2) = 99.                "true"
```

`answers` is a mutable Array, so it is compared with one: it equals no array literal, whatever it holds
(§1.11; [what a program writes](array-literals.md)).

Both grants are accepted at the collection's admission, before either callback begins, and a
callback's grants return only at its establishment (ADR-020 H.2, I.6). C0 is established first, in
enumeration order, as §20.13.2 asks; C1 may run ahead of C0's establishment as a candidate (ADR-020
J.2), its write buffered in its own child transaction, but its grant returns only at its own
establishment, after C0's. So C1's grant is active while C0 runs, and C0's read of slot 2 is an
`OwnershipError`: another execution of the same transaction meeting a transaction-local grant
(ADR-020 I.1). C0 is denied because C1's exclusive grant is active, not because C0 comes before C1.
C0 handles the error inside its own child transaction and establishes success with `#denied`; C1
writes 99 under its own grant, and the outer commit publishes it.

The answer does not depend on the physical order: a grant never returns before its holder's
establishment, and C1 is established after C0. The test does not withhold C1's grant until C1
begins, which would not test an all-at-once plan (§20.13.2's last paragraph).

## The scheduling qualification

§20.13.3: under another permitted execution a grant may already have returned before an otherwise
authorized access is attempted, and the access is then checked against the authority applicable
at that moment. The counterexample establishes that an earlier transaction position is not
authority; it does not require an error after the conflicting grant has validly ended.

Inside a transaction the family's own grants return only at establishments, which follow logical
order, so the qualification shows the other way round. C0 writes slot 1 under its grant, which
returns at C0's establishment; C1, established after C0, then reads slot 1:

```smalltalk
Transaction atomic: [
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
"#(#written 7)"
```

C1's read is admitted, and what it reads is C0's established write: transaction order decided
which tentative state contributes (§20.2), and the authority then applicable decided the access.
An earlier child meets a later child's active grant; a later child never meets an earlier child's,
since a callback that runs ahead of its turn waits for it there (ADR-020 J.3). Outside a
transaction an ordinary callback's grants return when it settles, and whether C0's read of slot 2
meets C1's grant depends on the schedule.

## When both children need the slot

A program that needs C0 and C1 to access slot 2 does not rely on child transaction order; it says
so in the authority plan. Explicit sequential lending — `ExampleTwoSlotStorage >> sequentialPlan`,
`BorrowRequest sequential: (slotFootprints at: 2)` — grants the slot to each callback in turn, in
input order, the next one only once the previous one's grant has returned, at its establishment
(§4.16.4, §4.16.5):

```smalltalk
storage at: 2 put: 1.
Transaction atomic: [
    #(1 2)
        parallelCollect: [ :position :authority |
            position = 1
                ifTrue: [ storage at: 2 ]
                ifFalse: [
                    storage at: 2 put: 99.
                    #updated ] ]
        under: fixture sequentialPlan ].
"#(1 #updated)"
```

C0 holds the slot first and reads it; C1 holds it after C0's establishment and writes it. A
sequentially lent callback always runs with its predecessors established (ADR-020 H.5), so what it
reads is its predecessors' established state.
