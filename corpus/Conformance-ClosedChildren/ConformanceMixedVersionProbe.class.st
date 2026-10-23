"The Smalltalk half of F-34.3-059's Rust companion, mt-conformance::tx_rows::
members_never_see_mixed_versions (spec §16.3, §16.7.2; ADR-020 C.3–C.5, R.1): an unscripted
workload in which no member of a family may observe two locations from two committed states.
runUnscripted: rounds starts a writer task that moves the pair x, y together — x = y in every
committed state, one transaction per step — and runs rounds transactions in the calling process,
each a parallelCollect: of four members that read x, yield and read y. A member that finds x ≠ y
answers #torn instead of #whole; the probe answers how many did: zero, because a read whose
version exceeds a member's read version extends its view, and the extension revalidates every
read the view depends on, so the member re-executes or its transaction retries before it can act
on a torn pair (C.4, C.5, E.1, E.3). The Rust harness boots the kernel image, runs the probe under
the reference executor (seeded) and a four-worker parallel executor over 64 seeds and asserts the
answer, as the stage-5 row R-3.4.1-01 runs ConformanceInstrumentationProbe; the in-image row test
is ConformanceWitnessTest >> testMixedVersionsAreRejected, scripted.

The writer moves the pair at most 16 times the number of rounds. Unbounded, it would starve the
transactions it races: each of its scheduling turns commits a move, a family's establishment
validates its member's reads against the current state (D.2) and a later member's extension
revalidates the retained ones (C.5), so under the reference executor's round-robin a family of
four practically never establishes while the writer runs, and the writer stopped only after the
last round — ADR-019 B.9 promises no progress under indefinite contention (§36). Bounded, the
rounds race it until it stops, then commit.

Written by WS-D6's round 1 against slice M6.0's vocabulary: until WS-T4.1 and WS-F4.1 had merged
the Rust test recorded itself skipped before it booted anything; WS-F4.1 bounded the writer."
Class {
	#name : #ConformanceMixedVersionProbe,
	#superclass : #IdentityObject,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #workload }
ConformanceMixedVersionProbe class >> movePair: anX and: aY until: aStop atMost: aCount [
	"The writer: until cell 1 of aStop is true, and at most aCount times, increment x and y together
	in one transaction, then yield."
	1 to: aCount do: [ :step |
		(aStop at: 1) ifTrue: [ ^ #stopped ].
		Transaction atomic: [
			anX at: 1 put: (anX at: 1) + 1.
			aY at: 1 put: (aY at: 1) + 1 ].
		Processor yield ].
	^ #stopped
]

{ #category : #workload }
ConformanceMixedVersionProbe class >> readPair: anX and: aY [
	"A member: read x, yield — a preemption point between the two reads —, read y; answer #whole
	when they agree and #torn otherwise."
	| x y |
	x := anX at: 1.
	Processor yield.
	y := aY at: 1.
	^ x = y
		ifTrue: [ #whole ]
		ifFalse: [ #torn ]
]

{ #category : #workload }
ConformanceMixedVersionProbe class >> runUnscripted: rounds [
	"Run rounds transactions of four members each against the writer task; answer the number of
	torn pairs the members observed (0 expected)."
	| x y stop writer var torn |
	x := SharedStorage size: 1 initial: 0.
	y := SharedStorage size: 1 initial: 0.
	stop := SharedStorage size: 1 initial: false.
	writer := Task execute: [
		ConformanceMixedVersionProbe movePair: x and: y until: stop atMost: rounds * 16 ].
	torn := 0.
	1 to: rounds do: [ :round |
		| answers |
		answers := Transaction atomic: [
			#(1 2 3 4) parallelCollect: [ :i | ConformanceMixedVersionProbe readPair: x and: y ] ].
		torn := torn + (answers count: [ :each | each == #torn ]) ].
	stop at: 1 put: true.
	writer observation value.
	^ torn
]
