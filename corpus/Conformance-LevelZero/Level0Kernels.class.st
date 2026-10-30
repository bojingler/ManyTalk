"The kernels of restricted Level 0's seeded pure workloads (ADR-022 F.3, G.1; spec §21.4, §25.4,
§30.1-30.2): the methods a Level0WorkloadRun sends as candidate sends, each one's own code storing
into no managed location, reading no thisContext and declaring no primitive (B.3: MAY_SPECULATE)
and carrying a loop or several sends (H.2's cost hint), so that a send of it may run as a
speculative attempt.

Class side — a class receiver, admitted (C.1) — the full set, by F.3's families:

- numeric: sumTo: (an Integer loop), digitSumOfFactorial: (LargeInteger arithmetic, \\ and //),
  gcdSumTo: (gcd:), harmonic: (Fraction reduction, exact), floatSeries: (a Float loop of square
  roots) and collatzLongestBelow: (an Integer loop with a nested one);
- value sequences: pipeline: (collect:, select:, reject:, inject:into: with pure blocks over an
  immutable sequence — an Interval or a read-only Array, asReadOnlyCopy) and map:over:, whose
  block argument the workload passes with an admissible manifest (it captures nothing, or a plain
  binding by copy) or an inadmissible one (it captures a var cell: the send is refused at
  candidacy and runs inline, B.2);
- strings: numbersJoined: (, and printString in a loop), shout:times: (asUppercase and reversed)
  and symbolFor:suffix:, which interns a new Symbol (asSymbol: the symbol table, which an attempt
  may not write — a guard; the send is re-executed inline, where the Symbol is interned);
- hashes: valueFactsOf:, Sets and Dictionaries of String values and the hash facts of the equal
  pairs it compares ((a hash = b hash) = (a = b), true for every equal pair by §2.4: the same in
  every execution), never a hash value; the identity-keyed structures are Level0Fixture
  hashedStructuresOf:, F-34.3-191's computation;
- signals, each after a loop: quotientsTo:by: (ZeroDivide when the divisor is 0),
  element:afterSumTo:of: (SubscriptOutOfBounds past the end) and unknownAfterSumTo: (a message no
  Integer understands, MessageNotUnderstood) — inside an attempt a signal ends it (ADR-022 C.4:
  cause exception), and the send re-executed inline signals into the issuing frame's handler
  (§25.4);
- guards after the work, C.7's scenario: sumTo:thenDatumOf:, an ordinary object's field read after
  the loop (owned mutable storage), and tallyAfterSumTo:, the shared cell Tally read after the loop
  — a var class variable, shared storage of region 0 —, each a guard inside an attempt: the attempt
  is dropped, the issuing frame rewound to the send and the send re-executed inline (C.7), the
  predictor suppressing the method after its first drop (H.2).

Instance side — an ordinary receiver whose methods never read its slots (NO_RECEIVER_READ, C.1:
the receiver admitted): sumTo:, harmonic: and digitSumOfFactorial:, the class side's loops,
so that a workload's kernels take both receiver shapes (F.3).

Tally is the class's one shared cell: a var class variable (ADR-014 §2), shared storage of region
0, read by tallyAfterSumTo:; its writer is the class-side initialize in the boot phase, and nothing
writes it afterwards — it is a cell only so that a speculative attempt may not read it (ADR-022
B.2, C.4: read_shared answers Guard). Written by WS-D8.2 (ADR-022 K.3, M8's round 2)."
Class {
	#name : #Level0Kernels,
	#superclass : #IdentityObject,
	#classVars : [ 'var Tally' ],
	#category : 'Conformance-LevelZero'
}

{ #category : #'class initialization' }
Level0Kernels class >> initialize [
	"Boot phase: the shared cell's value, which no method writes afterwards."
	Tally := 7
]

{ #category : #numeric }
Level0Kernels class >> sumTo: anInteger [
	"1 + 2 + … + anInteger by an Integer loop."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum
]

{ #category : #numeric }
Level0Kernels class >> digitSumOfFactorial: anInteger [
	"The sum of the decimal digits of anInteger factorial: LargeInteger arithmetic past 20."
	| var rest var sum |
	rest := anInteger factorial.
	sum := 0.
	[ rest > 0 ] whileTrue: [
		sum := sum + (rest \\ 10).
		rest := rest // 10 ].
	^ sum
]

{ #category : #numeric }
Level0Kernels class >> gcdSumTo: anInteger [
	"The sum of i gcd: anInteger * 6 for i from 1 to anInteger."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + (i gcd: anInteger * 6) ].
	^ sum
]

{ #category : #numeric }
Level0Kernels class >> harmonic: anInteger [
	"1/1 + 1/2 + … + 1/anInteger, exact: every addition a Fraction reduced by its gcd."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + (1 / i) ].
	^ sum
]

{ #category : #numeric }
Level0Kernels class >> floatSeries: anInteger [
	"The sum of the square roots of 1 … anInteger, a Float loop."
	| var sum |
	sum := 0.0.
	1 to: anInteger do: [ :i | sum := sum + i asFloat sqrt ].
	^ sum
]

{ #category : #numeric }
Level0Kernels class >> collatzLongestBelow: anInteger [
	"The start below anInteger whose Collatz chain is the longest, and its steps: { start. steps }."
	| var best var bestSteps var n var steps |
	best := 1.
	bestSteps := 0.
	1 to: anInteger - 1 do: [ :start |
		n := start.
		steps := 0.
		[ n > 1 ] whileTrue: [
			n := n even ifTrue: [ n // 2 ] ifFalse: [ 3 * n + 1 ].
			steps := steps + 1 ].
		steps > bestSteps ifTrue: [
			best := start.
			bestSteps := steps ] ].
	^ Array with: best with: bestSteps
]

{ #category : #sequences }
Level0Kernels class >> pipeline: aSequence [
	"collect:, select:, reject: and inject:into: with pure blocks over an immutable sequence:
	{ evens. odds. sum } of the elements' squares."
	| squares |
	squares := aSequence collect: [ :x | x * x ].
	^ Array
		with: (squares select: [ :x | x even ]) size
		with: (squares reject: [ :x | x even ]) size
		with: (squares inject: 0 into: [ :total :x | total + x ])
]

{ #category : #sequences }
Level0Kernels class >> map: aBlock over: aSequence [
	"aBlock over aSequence: { size. sum. first. last } of the results. The workload passes aBlock
	with an admissible manifest or an inadmissible one (ADR-022 B.2, C.1): the send is a candidate
	or runs inline, with the same answer."
	| mapped |
	mapped := aSequence collect: aBlock.
	^ Array
		with: mapped size
		with: (mapped inject: 0 into: [ :total :x | total + x ])
		with: mapped first
		with: mapped last
]

{ #category : #strings }
Level0Kernels class >> numbersJoined: anInteger [
	"The printStrings of 1 … anInteger joined by commas, by , in a loop."
	| var text |
	text := ''.
	1 to: anInteger do: [ :i |
		text := text isEmpty
			ifTrue: [ i printString ]
			ifFalse: [ text , ',' , i printString ] ].
	^ text
]

{ #category : #strings }
Level0Kernels class >> shout: aString times: anInteger [
	"aString upper-cased and reversed, then joined anInteger times."
	| shouted var text |
	shouted := aString asUppercase reversed.
	text := ''.
	1 to: anInteger do: [ :i | text := text , shouted ].
	^ text
]

{ #category : #strings }
Level0Kernels class >> symbolFor: aString suffix: anInteger [
	"A new Symbol, aString_anInteger_even: interning writes the symbol table, which no attempt may
	(a guard), so the send is re-executed inline, where the Symbol is interned."
	| text |
	text := aString , '_' , anInteger printString , '_' , anInteger even printString.
	^ text asSymbol
]

{ #category : #hashes }
Level0Kernels class >> valueFactsOf: anInteger [
	"A Set and a Dictionary of the String values '1' … anInteger and the facts they answer: { set
	size. dictionary size. every value found. the hash fact of every equal pair }. The pairs
	compared are equal Strings built twice, whose hashes agree by §2.4 in every execution; an
	unequal pair's hashes may collide, so no fact about one enters a digest (ADR-022 F.3)."
	| texts copies set dictionary var found var agree |
	texts := (1 to: anInteger) collect: [ :i | i printString ].
	copies := (1 to: anInteger) collect: [ :i | (i * 10 // 10) printString ].
	set := Set new.
	dictionary := Dictionary new.
	1 to: anInteger do: [ :i |
		set add: (texts at: i).
		dictionary at: (texts at: i) put: i ].
	found := 0.
	agree := 0.
	1 to: anInteger do: [ :i |
		((set includes: (copies at: i)) and: [ (dictionary at: (copies at: i)) = i ])
			ifTrue: [ found := found + 1 ].
		((texts at: i) hash = (copies at: i) hash) = ((texts at: i) = (copies at: i))
			ifTrue: [ agree := agree + 1 ] ].
	^ Array with: set size with: dictionary size with: found with: agree
]

{ #category : #signals }
Level0Kernels class >> quotientsTo: anInteger by: aDivisor [
	"The sum of i // aDivisor for i from 1 to anInteger: ZeroDivide when aDivisor is 0."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + (i // aDivisor) ].
	^ sum
]

{ #category : #signals }
Level0Kernels class >> element: anIndex afterSumTo: anInteger of: aSequence [
	"sumTo:'s loop, then aSequence at: anIndex: SubscriptOutOfBounds past its end."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum + (aSequence at: anIndex)
]

{ #category : #signals }
Level0Kernels class >> unknownAfterSumTo: anInteger [
	"sumTo:'s loop, then a message no Integer understands: MessageNotUnderstood."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum level0NoSuchSelector
]

{ #category : #guards }
Level0Kernels class >> sumTo: anInteger thenDatumOf: aFixture [
	"sumTo:'s loop, then the datum of aFixture, an ordinary object: owned mutable storage, a guard
	inside an attempt after the loop's work (ADR-022 B.2, C.7)."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum + aFixture datum
]

{ #category : #guards }
Level0Kernels class >> tallyAfterSumTo: anInteger [
	"sumTo:'s loop, then the shared cell Tally, a var class variable of region 0: a guard inside an
	attempt after the loop's work (ADR-022 B.2, C.4: read_shared answers Guard)."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum + Tally
]

{ #category : #numeric }
Level0Kernels >> sumTo: anInteger [
	"The class side's sumTo:, on an ordinary receiver whose slots this method never reads
	(NO_RECEIVER_READ, ADR-022 C.1)."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + i ].
	^ sum
]

{ #category : #numeric }
Level0Kernels >> harmonic: anInteger [
	"The class side's harmonic:, on an ordinary receiver (NO_RECEIVER_READ)."
	| var sum |
	sum := 0.
	1 to: anInteger do: [ :i | sum := sum + (1 / i) ].
	^ sum
]

{ #category : #numeric }
Level0Kernels >> digitSumOfFactorial: anInteger [
	"The class side's digitSumOfFactorial:, on an ordinary receiver (NO_RECEIVER_READ)."
	| var rest var sum |
	rest := anInteger factorial.
	sum := 0.
	[ rest > 0 ] whileTrue: [
		sum := sum + (rest \\ 10).
		rest := rest // 10 ].
	^ sum
]
