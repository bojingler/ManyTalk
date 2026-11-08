"I am a seeded interfering workload of broader Level 0 (ADR-028 K.2, K.3; spec §21.2, §21.5,
§23.7.2–23.7.4; slice WS-D9.2): Level0InterferenceWorkload seed: anInteger is a value, and
violations runs it — writer processes and chains over a few shared cells — and answers the
violations of K.3's invariants it found, an empty Array when there is none. My outcomes differ
legally from run to run (§21.5: the schedule decides which write a read sees), so no digest is
compared; the invariants are what every reference execution of the program keeps, whatever its
interleaving:

1. every value a process read was written to that location, or is the location's initial 0
   (every written value is unique, a SmallInteger encoding the writer, the program point and the
   iteration, never 0);
2. coherence: a process's successive reads of one location never go back in the sequence of
   writes one writer made to it (a stale release, or a recovery that re-reads an older value,
   breaks it);
3. every written value is written once — no two writes, of one process or of two, carry the same
   value —, so that a repeated write would show as a value read or left that no single write
   explains;
4. every location's final value, read once every process has ended, is its initial 0 or the last
   value its writer wrote to it (a released write retracted by a recovery leaves an earlier one).

The cells are SharedStorage of their own, one per location, so that no two locations share an orec
(ADR-028 C.3's conservative conflicts stay out). The processes, each a Task named for its role:
the chains ('chain1', 'chain2', …), whose iterations each send two pure kernels (Level0Kernels
sumTo: and gcdSumTo:, candidate sends under the flag) and read and write cells between them — the
first write of an iteration buffered, the reads after it validated at the release (D.3) —, and
the writers ('writer1', …), ordinary loops that write and read the cells, yielding between their
accesses. Each process records its reads and its writes, in program order, in Arrays of its own and
answers them; the driver checks the invariants over all of them and the final values. A chain's
method makes no block (its frame stays unmaterialised, its temporaries the rewind points, C.1).

Under manytalk --reference --level0=broad the seeds interleave the writers with the chains, and the
level0-trace binary's log of the same run is checked by tools/level0_diff.py trace (K.2): every read
the latest write of its location in projection order, program order, no value written twice.
Under --parallel the invariants are the check, no log being exact there. Without the flag, or
inside RuntimeDiagnostics withoutLevelZeroDo:, the same invariants hold: they are the reference
execution's. Level0WorkloadTest >> testTheInterferingWorkloadKeepsItsInvariants runs me. Written by
WS-D9.2 (ADR-028 K.3, M9's round 2)."
Class {
	#name : #Level0InterferenceWorkload,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #seed ],
	#category : 'Conformance-LevelZero'
}

{ #category : #'instance creation' }
Level0InterferenceWorkload class >> seed: anInteger [
	"The workload of seed anInteger, a value: the same seed draws the same processes, cells and
	iterations (the schedule is the runner's)."
	^ self basicNew
		setSeed: anInteger;
		complete
]

{ #category : #values }
Level0InterferenceWorkload class >> valueOf: aProcess point: aPoint iteration: anInteger [
	"The unique value process aProcess writes at program point aPoint of iteration anInteger: never
	0, the cells' initial value."
	^ (aProcess * 100 + aPoint) * 100000 + anInteger
]

{ #category : #bodies }
Level0InterferenceWorkload class >> chain: aNumber over: cells plan: aPlan iterations: anInteger [
	"A chain process, number aNumber (its values' writer): anInteger iterations, each sending two
	pure kernels — each a segment under --level0=broad — with reads and writes of the cells aPlan
	names, { x. y. z }, between them: segment 1 reads x (before the chain's first buffered write,
	placed where it is made), writes y (that first write) and reads z (validated at the release),
	segment 2 reads x again (validated at its release) and writes x; then both results are
	observed. The values are inlined arithmetic (valueOf:point:iteration:'s), so that no send
	resolves a segment early. Answers { reads. writes. total }, reads and writes read-only Arrays of
	location, value pairs in program order. An Array first: a task issues attempts only once its
	home region exists (ADR-022 C.1 item 3)."
	| x y z reads writes var r var w var total |
	reads := Array new: 3 * anInteger * 2.
	writes := Array new: 2 * anInteger * 2.
	Processor activeProcess name: 'chain' , aNumber printString.
	x := aPlan at: 1.
	y := aPlan at: 2.
	z := aPlan at: 3.
	r := 0.
	w := 0.
	total := 0.
	1 to: anInteger do: [ :i |
		| f g v1 v2 v3 first second |
		first := (aNumber * 100 + 1) * 100000 + i.
		second := (aNumber * 100 + 2) * 100000 + i.
		f := Level0Kernels sumTo: 40 + i.
		v1 := (cells at: x) at: 1.
		reads at: r + 1 put: x.
		reads at: r + 2 put: v1.
		(cells at: y) at: 1 put: first.
		writes at: w + 1 put: y.
		writes at: w + 2 put: first.
		v2 := (cells at: z) at: 1.
		reads at: r + 3 put: z.
		reads at: r + 4 put: v2.
		g := Level0Kernels gcdSumTo: 10 + i.
		v3 := (cells at: x) at: 1.
		reads at: r + 5 put: x.
		reads at: r + 6 put: v3.
		(cells at: x) at: 1 put: second.
		writes at: w + 3 put: x.
		writes at: w + 4 put: second.
		r := r + 6.
		w := w + 4.
		total := total + f + g ].
	^ (Array
		with: (reads copyFrom: 1 to: r) asReadOnlyCopy
		with: (writes copyFrom: 1 to: w) asReadOnlyCopy
		with: total) asReadOnlyCopy
]

{ #category : #bodies }
Level0InterferenceWorkload class >> writer: aNumber over: cells plan: aPlan iterations: anInteger [
	"A writer process, number aNumber: anInteger iterations of ordinary accesses, yielding between
	them — write cell aPlan's first, read its second, write its second —, so that its writes fall
	among the chains' segments. Answers { reads. writes. 0 } as chain:over:plan:iterations: does."
	| x y reads writes var r var w |
	Processor activeProcess name: 'writer' , aNumber printString.
	x := aPlan at: 1.
	y := aPlan at: 2.
	reads := Array new: 2 * anInteger.
	writes := Array new: 4 * anInteger.
	r := 0.
	w := 0.
	1 to: anInteger do: [ :i |
		| v first second |
		first := self valueOf: aNumber point: 1 iteration: i.
		second := self valueOf: aNumber point: 2 iteration: i.
		(cells at: x) at: 1 put: first.
		writes at: w + 1 put: x.
		writes at: w + 2 put: first.
		w := w + 2.
		Processor yield.
		v := (cells at: y) at: 1.
		reads at: r + 1 put: y.
		reads at: r + 2 put: v.
		r := r + 2.
		Processor yield.
		(cells at: y) at: 1 put: second.
		writes at: w + 1 put: y.
		writes at: w + 2 put: second.
		w := w + 2.
		Processor yield ].
	^ (Array
		with: (reads copyFrom: 1 to: r) asReadOnlyCopy
		with: (writes copyFrom: 1 to: w) asReadOnlyCopy
		with: 0) asReadOnlyCopy
]

{ #category : #initialization }
Level0InterferenceWorkload >> setSeed: anInteger [
	seed := anInteger
]

{ #category : #accessing }
Level0InterferenceWorkload >> seed [
	^ seed
]

{ #category : #drawing }
Level0InterferenceWorkload >> draws [
	"The seed's draws, a linear congruential generator as Level0WorkloadRun's: { cells. chains.
	writers. iterations. plans }, each plan { x. y. z } of cell indices, the chains' first."
	| var state cells chains writers iterations plans next |
	state := seed.
	next := [ :bound |
		state := state * 1103515245 + 12345 \\ 2147483648.
		state // 65536 \\ bound ].
	cells := 3 + (next value: 2).
	chains := 2 + (next value: 2).
	writers := 1 + (next value: 2).
	iterations := 8 + (next value: 9).
	plans := (1 to: chains + writers) collect: [ :k |
		| x y z |
		x := 1 + (next value: cells).
		y := 1 + (x + (next value: cells - 1) \\ cells).
		z := 1 + (next value: cells).
		(Array with: x with: y with: z) asReadOnlyCopy ].
	^ Array with: cells with: chains with: writers with: iterations with: plans
]

{ #category : #running }
Level0InterferenceWorkload >> run [
	"Runs the workload: the cells, every process as a Task, the answers once all have ended and the
	cells' final values. Answers { answers. finals }, answers in the processes' order (chains
	first), each { reads. writes. total }."
	| draws count chains writers iterations plans cells tasks answers finals |
	draws := self draws.
	count := draws at: 1.
	chains := draws at: 2.
	writers := draws at: 3.
	iterations := draws at: 4.
	plans := draws at: 5.
	cells := ((1 to: count) collect: [ :i | SharedStorage size: 1 initial: 0 ]) asReadOnlyCopy.
	tasks := (1 to: chains + writers) collect: [ :k |
		| plan |
		plan := plans at: k.
		k <= chains
			ifTrue: [ Task execute: [ Level0InterferenceWorkload chain: k over: cells plan: plan iterations: iterations ] ]
			ifFalse: [ Task execute: [ Level0InterferenceWorkload writer: k over: cells plan: plan iterations: iterations ] ] ].
	answers := tasks collect: [ :each | each observation value ].
	finals := cells collect: [ :each | each at: 1 ].
	^ Array with: answers with: finals
]

{ #category : #running }
Level0InterferenceWorkload >> violations [
	"Runs the workload and answers K.3's violations it found (my class comment's invariants 1 to 4),
	each a String, as an Array: empty when every invariant held."
	| outcome answers finals found writers |
	outcome := self run.
	answers := outcome at: 1.
	finals := outcome at: 2.
	found := OrderedCollection new.
	"value -> { location. writer. its ordinal among the writer's writes to the location }"
	writers := Dictionary new.
	answers doWithIndex: [ :answer :writer |
		| ordinals writes |
		ordinals := Dictionary new.
		writes := answer at: 2.
		1 to: writes size by: 2 do: [ :i |
			| location value ordinal |
			location := writes at: i.
			value := writes at: i + 1.
			ordinal := (ordinals at: location ifAbsent: [ 0 ]) + 1.
			ordinals at: location put: ordinal.
			(writers includesKey: value)
				ifTrue: [ found add: 'the value ' , value printString , ' written twice' ]
				ifFalse: [ writers at: value put: (Array with: location with: writer with: ordinal) ] ] ].
	answers doWithIndex: [ :answer :reader |
		| reads last |
		reads := answer at: 1.
		"location -> writer -> the last ordinal this reader read of it"
		last := Dictionary new.
		1 to: reads size by: 2 do: [ :i |
			| location value |
			location := reads at: i.
			value := reads at: i + 1.
			(value = 0 and: [ last includesKey: location ]) ifTrue: [
				found add: 'process ' , reader printString , ' read the initial 0 at cell ' , location printString , ' after a written value' ].
			value = 0 ifFalse: [
				| record |
				record := writers at: value ifAbsent: [ nil ].
				record isNil
					ifTrue: [ found add: 'process ' , reader printString , ' read ' , value printString , ' at cell ' , location printString , ', which nobody wrote' ]
					ifFalse: [
						(record at: 1) = location
							ifFalse: [ found add: 'process ' , reader printString , ' read ' , value printString , ' at cell ' , location printString , ', written to cell ' , (record at: 1) printString ]
							ifTrue: [
								| byWriter previous |
								byWriter := last at: location ifAbsentPut: [ Dictionary new ].
								previous := byWriter at: (record at: 2) ifAbsent: [ 0 ].
								(record at: 3) < previous ifTrue: [
									found add: 'process ' , reader printString , ' read cell ' , location printString , ' going back in writer ' , (record at: 2) printString , '''s sequence: write ' , (record at: 3) printString , ' after write ' , previous printString ].
								byWriter at: (record at: 2) put: ((record at: 3) max: previous) ] ] ] ] ].
	finals doWithIndex: [ :value :location |
		value = 0 ifFalse: [
			| record var lastOrdinal |
			record := writers at: value ifAbsent: [ nil ].
			record isNil
				ifTrue: [ found add: 'cell ' , location printString , ' ends with ' , value printString , ', which nobody wrote' ]
				ifFalse: [
					lastOrdinal := 0.
					writers keysAndValuesDo: [ :each :other |
						((other at: 1) = location and: [ (other at: 2) = (record at: 2) ])
							ifTrue: [ lastOrdinal := lastOrdinal max: (other at: 3) ] ].
					((record at: 1) = location and: [ (record at: 3) = lastOrdinal ]) ifFalse: [
						found add: 'cell ' , location printString , ' ends with ' , value printString , ', not its writer''s last write to it' ] ] ] ].
	^ found asArray asReadOnlyCopy
]
