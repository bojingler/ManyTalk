"One run of a Level0Workload (ADR-022 F.2, F.3; spec §21.4, §23.7, §25): the driver that sends
F.3's kernels as candidate sends and answers their results, the committed projection's visible
content, which Level0Workload's digest prints.

I am an ordinary object of the process that runs me, and every method of mine reads one of my
fields — each family records its own result in results —, so none of my sends is ever a candidate
(ADR-022 C.1: an ordinary receiver is admitted only when the method never reads its slots) and
every method runs inline in the continuation: the sends I make of Level0Kernels and Level0Fixture
are the candidate sends, each family issuing all of its kernels before it observes any of their
results — a return, a send's operand or a store resolves them (D.3) —, the n-way shape of G.1's
kernels. My draws come first in every family (next: stores into my field state, a managed store,
which is a barrier, E.1 row 10), so that no store of mine resolves a kernel before the family
observes it.

The families (F.3), in this order:

- numeric: two to eight independent sends — the width drawn — of sumTo:, harmonic:,
  digitSumOfFactorial:, gcdSumTo:, floatSeries: and collatzLongestBelow:, of about 10 to 1 000 µs,
  class-side (a class receiver) and instance-side (kernels, an ordinary Level0Kernels under
  NO_RECEIVER_READ): both receiver shapes, C.1;
- sequences: pipeline: and map:over: over an Interval and a read-only Array (asReadOnlyCopy), the
  blocks of map:over: admissible (capturing nothing, or a plain binding by copy) and
  inadmissible (capturing a var cell: the send runs inline, B.2), and a pipeline of the corpus's
  own collect: and inject:into:;
- strings: numbersJoined:, shout:times: and symbolFor:suffix: (asSymbol: a guard, re-executed
  inline), and the corpus's reversed and asUppercase;
- hashes: Level0Fixture hashedStructuresOf: (F-34.3-191's identity keys, their IdentitySet and
  IdentityDictionary) and Level0Kernels valueFactsOf:, of which the digest keeps facts — every key
  found, each key's identityHash the hash observed while the structures were built, the sizes —
  and never a hash value or a bucket order, which differ between executions (§21.4 preserves
  observed hashes within an execution, F.3);
- signals: ZeroDivide, SubscriptOutOfBounds and MessageNotUnderstood signalled by kernels after
  their loops and handled in the issuing frame, the digest keeping the exceptions' class names;
- prefix: C.7's scenario — two sends whose attempts a guard drops after their loops (the datum of
  fixture, an ordinary object; the shared cell Level0Kernels' Tally), then a long prefix of the
  continuation that reads owned slots (fixture's datum) and a shared cell (cell, a SharedStorage)
  and computes, then a pure send, then the observation: the rewind discards the prefix's reads
  and the replay reads them again (§23.7.4);
- thrash: twelve sends of a method whose every attempt a guard drops, each observed at once —
  attempts that never pay, which the predictor suppresses after its first drop (H.2, §27.5);
- corpus: the corpus's own pure methods sampled by their selectors (factorial, gcd:, bitShift:,
  hex, printString, asUppercase, substrings, reversed, inject:into:, select:, isPowerOfTwo).

Broader Level 0's chain kinds (ADR-028 K.3; slice WS-D9.2), the families a Level0Workload of
seed:kinds: runs in place of F.3's — each method making no block of its own, so that its frame
stays unmaterialised and its temporaries are the segments' rewind points (C.1), the blocks it needs
made by another method (counterBlocks) before its first send:

- stores: four independent pure sends of the kernels, the segments between them storing into an
  instance variable of an ordinary object of the run's own (Level0Fixture datum:), a var cell
  through its block, and an Array the family made — owned stores in place under the undo log, each
  segment released at the observation;
- shared: three pure sends, the segments between them reading a SharedStorage cell the family made
  and writing the others — the first buffered write placing the later reads at the releases (D.3
  step 2) —, one process: every release succeeds;
- recovered: a send of Level0Kernels sumTo:thenDatumOf:, whose attempt a guard drops after its
  loop, with its segment storing into an ordinary object and an Array and buffering a shared
  write, then a pure send: the drop recovers the segment — the undo log replayed, the redo buffer
  and the read set truncated —, the send runs inline and the suffix again.

Written by WS-D8.2 (ADR-022 K.3, M8's round 2); the chain kinds by WS-D9.2 (ADR-028 K.3)."
Class {
	#name : #Level0WorkloadRun,
	#superclass : #IdentityObject,
	#instVars : [ 'workload', 'state', 'fixture', 'cell', 'kernels', 'results' ],
	#category : 'Conformance-LevelZero'
}

{ #category : #'instance creation' }
Level0WorkloadRun class >> on: aWorkload [
	"A run of aWorkload, a Level0Workload: its draws start from the workload's seed."
	^ self new setWorkload: aWorkload
]

{ #category : #initialization }
Level0WorkloadRun >> setWorkload: aWorkload [
	"The run's state: the draws' generator, the ordinary object whose datum the guarded kernels
	read, the shared cell the prefix reads (its creation an authority operation, made before any
	kernel is issued) and the ordinary receiver of the instance-side kernels."
	workload := aWorkload.
	state := aWorkload seed.
	fixture := Level0Fixture datum: aWorkload seed \\ 97.
	cell := SharedStorage size: 1 initial: aWorkload seed \\ 89.
	kernels := Level0Kernels new.
	results := OrderedCollection new
]

{ #category : #drawing }
Level0WorkloadRun >> next: anInteger [
	"The next seeded draw, an Integer from 0 to anInteger - 1: a linear congruential generator
	started at the workload's seed, so that a seed draws the same in every execution."
	state := state * 1103515245 + 12345 \\ 2147483648.
	^ state // 65536 \\ anInteger
]

{ #category : #running }
Level0WorkloadRun >> run [
	"Every family's results, in order: an Array of Arrays, each headed by its family's name. Each
	family records its own result in results — the field read that keeps it inline (C.1). A
	workload of chain kinds runs those families alone, in its order (ADR-028 K.3)."
	workload kinds isNil ifFalse: [
		workload kinds do: [ :each | self perform: each ].
		^ results asArray ].
	self
		numeric;
		sequences;
		strings;
		hashes;
		signals;
		prefix;
		thrash;
		corpus.
	^ results asArray
]

{ #category : #running }
Level0WorkloadRun >> digest [
	"The run's digest: its results' printStrings, space-separated (ADR-022 F.3)."
	| builder |
	self run.
	builder := StringBuilder new.
	results do: [ :each |
		builder size > 0 ifTrue: [ builder space ].
		builder print: each ].
	^ builder contents
]

{ #category : #families }
Level0WorkloadRun >> numeric [
	"Two to eight independent numeric sends, both receiver shapes, every one issued before any is
	observed (G.1's n-way kernel; F.3's numeric kernels)."
	| width na nb nc nd ne nf ng nh a b var c var d var e var f var g var h |
	width := 2 + (self next: 7).
	na := 64 + (self next: 2000).
	nb := 4 + (self next: 20).
	nc := 20 + (self next: 30).
	nd := 10 + (self next: 150).
	ne := 20 + (self next: 600).
	nf := 64 + (self next: 2000).
	ng := 8 + (self next: 20).
	nh := 20 + (self next: 30).
	a := Level0Kernels sumTo: na.
	b := kernels harmonic: nb.
	width > 2 ifTrue: [ c := Level0Kernels digitSumOfFactorial: nc ].
	width > 3 ifTrue: [ d := Level0Kernels gcdSumTo: nd ].
	width > 4 ifTrue: [ e := Level0Kernels floatSeries: ne ].
	width > 5 ifTrue: [ f := kernels sumTo: nf ].
	width > 6 ifTrue: [ g := Level0Kernels collatzLongestBelow: ng ].
	width > 7 ifTrue: [ h := kernels digitSumOfFactorial: nh ].
	^ results add: (Array
		with: #numeric
		with: width
		with: (Array with: a with: b with: c with: d)
		with: (Array with: e with: f with: g with: h))
]

{ #category : #families }
Level0WorkloadRun >> sequences [
	"Value-sequence pipelines with pure blocks over an Interval and a read-only Array (F.3), the
	blocks of map:over: with an admissible manifest — capturing nothing, or the plain binding k by
	copy — and an inadmissible one — capturing the var cell offset, so that the send is refused at
	candidacy and runs inline (ADR-022 B.2, C.1) —, and the corpus's own collect: and inject:into:."
	| n k length interval readOnly var offset a b c d e f |
	n := 20 + (self next: 120).
	k := 1 + (self next: 9).
	length := 8 + (self next: 24).
	interval := 1 to: n.
	readOnly := ((1 to: length) collect: [ :i | i * k ]) asReadOnlyCopy.
	offset := k + 1.
	a := Level0Kernels pipeline: interval.
	b := Level0Kernels pipeline: readOnly.
	c := Level0Kernels map: [ :x | x * 3 + 1 ] over: interval.
	d := Level0Kernels map: [ :x | x * k ] over: readOnly.
	e := Level0Kernels map: [ :x | x + offset ] over: interval.
	f := (interval collect: [ :x | x \\ k ]) inject: 0 into: [ :total :x | total + x ].
	^ results add: (Array
		with: #sequences
		with: (Array with: a with: b with: c)
		with: (Array with: d with: e with: f))
]

{ #category : #families }
Level0WorkloadRun >> strings [
	"String building (F.3): , and printString in a loop, asUppercase and reversed, and a new Symbol
	(asSymbol, a guard inside an attempt: re-executed inline), beside the corpus's own reversed and
	asUppercase sent here."
	| n times word suffix joined shouted symbol mirrored |
	n := 4 + (self next: 9).
	times := 1 + (self next: 6).
	word := #('level' 'zero' 'pure' 'prefetch' 'deferred') at: 1 + (self next: 5).
	suffix := self next: 1000.
	joined := Level0Kernels numbersJoined: n.
	shouted := Level0Kernels shout: word times: times.
	symbol := Level0Kernels symbolFor: word suffix: suffix.
	mirrored := word reversed , word asUppercase.
	^ results add: (Array
		with: #strings
		with: joined size
		with: (joined copyFrom: 1 to: (joined size min: 12))
		with: shouted
		with: symbol
		with: mirrored)
]

{ #category : #families }
Level0WorkloadRun >> hashes [
	"Hash-dependent structures built inside pure sends (F.3; F-34.3-191's shape): identity keys
	with their IdentitySet and IdentityDictionary, and Sets and Dictionaries of String values. The
	digest keeps facts — every key found with its value, each key's identityHash the hash observed
	while the structures were built, the sizes, the value pairs' hash facts — and never a hash value
	or a bucket order (§2.2-2.4; ADR-022 F.3)."
	| n m structures facts keys set dictionary hashes var found var agreeing |
	n := 8 + (self next: 24).
	m := 4 + (self next: 20).
	structures := Level0Fixture hashedStructuresOf: n.
	facts := Level0Kernels valueFactsOf: m.
	keys := structures at: 1.
	set := structures at: 2.
	dictionary := structures at: 3.
	hashes := structures at: 4.
	found := 0.
	agreeing := 0.
	keys with: hashes do: [ :key :hash |
		((set includes: key) and: [ (dictionary at: key) = key first ])
			ifTrue: [ found := found + 1 ].
		hash = key identityHash ifTrue: [ agreeing := agreeing + 1 ] ].
	^ results add: (Array
		with: #hashes
		with: (Array with: n with: found with: agreeing with: set size with: dictionary size)
		with: facts)
]

{ #category : #families }
Level0WorkloadRun >> signals [
	"Sends that signal after their loops, each handled in the issuing frame (F.3; §25.4): inside an
	attempt the signal ends it (ADR-022 C.4, cause exception), and the send re-executed inline
	signals into the handler here; the digest keeps the exceptions' class names."
	| n index quotient element unknown plain |
	n := 10 + (self next: 200).
	index := 4 + (self next: 4).
	quotient := [ Level0Kernels quotientsTo: n by: 0 ] on: ZeroDivide do: [ :e | e class name ].
	element := [ Level0Kernels element: index afterSumTo: n of: #(1 2 3) ]
		on: SubscriptOutOfBounds
		do: [ :e | e class name ].
	unknown := [ Level0Kernels unknownAfterSumTo: n ]
		on: MessageNotUnderstood
		do: [ :e | e return: e class name ].
	plain := Level0Kernels quotientsTo: n by: 3.
	^ results add: (Array with: #signals with: quotient with: element with: unknown with: plain)
]

{ #category : #families }
Level0WorkloadRun >> prefix [
	"C.7's scenario (F.3): two sends whose attempts a guard drops after their loops — the datum of
	fixture, an ordinary object, and the shared cell Tally —, then a long prefix of the continuation
	that reads owned slots (fixture's datum) and a shared cell (cell) and computes, then a pure
	send, then the observation. A drop rewinds the frame to its send: the prefix's reads were
	provisional observations, which the replay makes again (§23.7.4)."
	| n datumSum tallySum seenDatum seenCell var work pure |
	n := 100 + (self next: 900).
	datumSum := Level0Kernels sumTo: n thenDatumOf: fixture.
	tallySum := Level0Kernels tallyAfterSumTo: n.
	seenDatum := fixture datum.
	seenCell := cell at: 1.
	work := 0.
	1 to: n do: [ :i | work := work + (i \\ 7) ].
	pure := Level0Kernels sumTo: n.
	^ results add: (Array
		with: #prefix
		with: (Array with: datumSum with: tallySum with: pure)
		with: (Array with: seenDatum with: seenCell with: work))
]

{ #category : #families }
Level0WorkloadRun >> thrash [
	"Attempts that never pay (F.6's progress; ADR-022 H.2, §26.3, §27.5): twelve sends of a method
	whose every attempt a guard drops, each observed at once by the next addition; the predictor
	suppresses the method after its first drop, so most of the twelve run inline untried."
	| n var total |
	n := 20 + (self next: 200).
	total := 0.
	1 to: 12 do: [ :i | total := total + (Level0Kernels sumTo: n + i thenDatumOf: fixture) ].
	^ results add: (Array with: #thrash with: total)
]

{ #category : #families }
Level0WorkloadRun >> corpus [
	"The corpus's own pure methods sampled by their selectors (F.3): one of four pairs of sites of
	the numeric and string protocols by the draw, beside a sequence pipeline and a count, every one
	sent from here."
	| n pick var number var text sum powers printed |
	n := 10 + (self next: 40).
	pick := self next: 4.
	pick = 0 ifTrue: [
		number := n factorial.
		text := 'restricted level zero' asUppercase ].
	pick = 1 ifTrue: [
		number := n * 7 gcd: 84.
		text := 'restricted level zero' substrings ].
	pick = 2 ifTrue: [
		number := (1 bitShift: n) printString.
		text := 'restricted level zero' reversed ].
	pick = 3 ifTrue: [
		number := n hex.
		text := (1 to: n) asArray reversed ].
	sum := (1 to: n) inject: 0 into: [ :total :x | total + (x * x) ].
	powers := ((1 to: n * 4) select: [ :x | x isPowerOfTwo ]) size.
	printed := (n * 1000003) printString size.
	^ results add: (Array
		with: #corpus
		with: pick
		with: number
		with: text
		with: (Array with: sum with: powers with: printed))
]

{ #category : #'chain kinds' }
Level0WorkloadRun >> counterBlocks [
	"An increment and a reader over a var cell captured in a re-executed inlined block (ADR-012: a
	cell per iteration), made here so that the chain kinds' frames make no block (ADR-028 C.1)."
	| var blocks |
	1 to: 1 do: [ :i |
		| var cell |
		cell := 0.
		blocks := Array with: [ cell := cell + 1 ] with: [ cell ] ].
	^ blocks
]

{ #category : #'chain kinds' }
Level0WorkloadRun >> stores [
	"ADR-028 K.3's stores kind: four independent pure sends, each opening a segment, the segments
	storing into an ordinary object's instance variable, a var cell (its block's increment) and an
	Array the family made — owned stores, logged in place — before the observation releases them."
	| n m box counter array a b c d |
	n := 64 + (self next: 900).
	m := 4 + (self next: 16).
	box := Level0Fixture datum: 0.
	counter := self counterBlocks.
	array := Array new: 8.
	a := Level0Kernels sumTo: n.
	box datum: n.
	array at: 1 put: n * 2.
	(counter at: 1) value.
	b := kernels harmonic: m.
	array at: 2 put: box datum + 1.
	(counter at: 1) value.
	c := Level0Kernels gcdSumTo: 10 + (n \\ 50).
	box datum: box datum + m.
	array at: 3 put: (array at: 1) + (array at: 2).
	d := kernels sumTo: n + m.
	array at: 4 put: m.
	^ results add: (Array
		with: #stores
		with: (Array with: a with: b with: c with: d)
		with: (Array with: box datum with: (counter at: 2) value)
		with: array asReadOnlyCopy)
]

{ #category : #'chain kinds' }
Level0WorkloadRun >> shared [
	"ADR-028 K.3's shared kind: three pure sends, the segments between them reading the cell source
	(a read before the chain's first buffered write is placed where it is made, the later ones at
	the releases, D.3 step 2) and writing the cells of sink, which the family made — the run's own
	shared storage, one process, so that every release succeeds."
	| n m source sink a b c s1 s2 |
	n := 64 + (self next: 900).
	m := 4 + (self next: 16).
	source := SharedStorage size: 1 initial: n.
	sink := SharedStorage size: 3 initial: 0.
	a := Level0Kernels sumTo: n.
	s1 := source at: 1.
	sink at: 1 put: s1 + 1.
	b := Level0Kernels digitSumOfFactorial: m.
	s2 := source at: 1.
	sink at: 2 put: s2 * 2.
	sink at: 3 put: (sink at: 3) + m.
	c := kernels harmonic: m.
	sink at: 3 put: (sink at: 3) + 1.
	^ results add: (Array
		with: #shared
		with: (Array with: a with: b with: c)
		with: (Array with: (sink at: 1) with: (sink at: 2) with: (sink at: 3)))
]

{ #category : #'chain kinds' }
Level0WorkloadRun >> recovered [
	"ADR-028 K.3's recovered kind: Level0Kernels sumTo:thenDatumOf: — its attempt dropped by a guard
	after its loop (the datum of guard, an ordinary object) — opens a segment that stores into an
	ordinary object's field and an Array and buffers a shared write, then a pure send opens a second:
	the drop recovers the first segment (the undo log replayed, the redo buffer and the read set
	truncated), the second's slot dropped with it, the send runs inline and the suffix again, so
	that the family answers what it answers without Level 0."
	| n box guard array cell a b |
	n := 64 + (self next: 900).
	box := Level0Fixture datum: n.
	guard := Level0Fixture datum: 1 + (self next: 9).
	array := Array new: 4.
	cell := SharedStorage size: 2 initial: 0.
	a := Level0Kernels sumTo: n thenDatumOf: guard.
	box datum: box datum + 1.
	array at: 1 put: box datum.
	cell at: 1 put: (cell at: 2) + n.
	b := Level0Kernels sumTo: n + 1.
	array at: 2 put: (array at: 1) * 2.
	cell at: 2 put: n.
	^ results add: (Array
		with: #recovered
		with: (Array with: a with: b)
		with: (Array with: box datum with: (cell at: 1) with: (cell at: 2))
		with: array asReadOnlyCopy)
]
