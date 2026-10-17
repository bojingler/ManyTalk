"Example 11 of spec §33.6: shared callable state expressed through an explicit shared
capability (§4.14, §6.9.3–6.9.4, §7.5).

A safe callable has no live binding to its creator: a mutable lexical cell it references must be
snapshotted, and every invocation then gets a private copy of the cell (§6.9.4, example 10). So
how do several invocations — in several processes — share state? Not through the lexical
environment: the minimum model never relocates a cell out of a live activation (§6.8.5). Shared
state is explicit shared storage (§4.14): SharedStorage size:initial: answers a SharedReference, a
bearer capability over versioned cells behind one access barrier. The reference is admissible for
repeated sharing (§4.14.3, §7.5), so a safe callable may capture it (F-34.3-147): the template
records the reference, every invocation — whichever process runs it — writes through the same
barrier, and each at: and at:put: is one linearizable event (§4.14.2).

In the example, tally := [ :slot :n | shared at: slot put: n ] asSafeCallableSnapshotting:
#(shared) is invoked by two futures writing different slots; the creator reads both values back
through its own reference. No lexical cell was shared: a cell-based version of the same idea
cannot be constructed without a plan (§6.9.3), and with a snapshot plan the invocations increment
private cells, so the creator's counter stays 0. The read-only attenuation (§4.14.3) shows the
capability discipline: a callable over the read-only reference reads, and its write fails in the
invoking process with OwnershipError before the cell is inspected. The mode of the reference
crosses with it. See docs/programming-model/11-shared-callable-state.md."
Class {
	#name : #Example11SharedCallableState,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example11SharedCallableState >> testSharedStateThroughAnExplicitSharedCapability [
	<conforms: 'E-33.6-11'>
	| shared tally left right counter bump readOnly reader writer |
	shared := SharedStorage size: 2 initial: 0.
	"The shared reference is the explicit capability: admissible as a capture (F-34.3-147),
	recorded in the template, written through the one access barrier by every invocation."
	tally := [ :slot :n | shared at: slot put: n ] asSafeCallableSnapshotting: #(shared).
	left := [ tally value: 1 value: 10 ] futureSnapshotting: #(tally).
	right := [ tally value: 2 value: 20 ] futureSnapshotting: #(tally).
	self assert: 10 equals: left value.
	self assert: 20 equals: right value.
	self assert: 10 equals: (shared at: 1).
	self assert: 20 equals: (shared at: 2).
	"No lexical cell was shared. A cell-based version is rejected without a plan (§6.9.3) ..."
	counter := 0.
	self should: [ [ counter := counter + 1 ] asSafeCallable ] raise: InvalidCapture.
	"... and with a snapshot plan each invocation increments its own private cell (§6.9.4): two
	invocations in two processes both answer 1 and the creator's cell stays 0."
	bump := [ counter := counter + 1 ] asSafeCallableSnapshotting: #(counter).
	self assert: 1 equals: ([ bump value ] futureSnapshotting: #(bump)) value.
	self assert: 1 equals: ([ bump value ] futureSnapshotting: #(bump)) value.
	self assert: 0 equals: counter.
	"The capability keeps its mode across the boundary (§4.14.3, §7.5): a callable over the
	read-only reference reads; its write fails in the invoking process (the child's failure is
	delivered typed, as a fresh OwnershipError, §19.11.8), and the cell is unchanged."
	readOnly := shared readOnly.
	reader := [ :slot | readOnly at: slot ] asSafeCallableSnapshotting: #(readOnly).
	self assert: 10 equals: ([ reader value: 1 ] futureSnapshotting: #(reader)) value.
	writer := [ :slot | readOnly at: slot put: 0 ] asSafeCallableSnapshotting: #(readOnly).
	self should: [ ([ writer value: 1 ] futureSnapshotting: #(writer)) value ] raise: OwnershipError.
	self should: [ writer value: 1 ] raise: OwnershipError.
	self assert: 10 equals: (shared at: 1).
	"The storage outlives its creator's interest in it: a reference answered by a child reads
	what the child wrote (§4.14.4)."
	self assert: 7 equals: (([ :reference | [ reference at: 1 put: 7. reference readOnly ] future ] value: shared) value at: 1)
]
