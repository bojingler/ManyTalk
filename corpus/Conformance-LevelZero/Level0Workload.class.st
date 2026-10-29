"I am a seeded pure workload of restricted Level 0's differential oracle (ADR-022 F.2, F.3; spec
§21.4): Level0Workload seed: anInteger is a value, run answers my kernels' results in order, and
digest the String that is the committed projection's visible content of a run — the results'
printStrings, space-separated —, which Level0WorkloadTest and Level0ProgressTest compare between a
run under the session's flag and one inside RuntimeDiagnostics withoutLevelZeroDo:.

This is WS-D8.1's skeleton (ADR-022 K.2, round 1) with two kernels — the sum of a seeded range as
a class-side send of Level0Fixture, a class receiver, and as an instance-side send of an ordinary
Level0Fixture whose method never reads its slots (C.1's two receiver shapes) —, both issued before
either result is observed, the n-way shape of G.1's kernels. WS-D8.2 fills F.3's workloads: the
numeric kernels (Integer and LargeInteger arithmetic, gcd:, Fraction reduction, Float loops) in
2- to 8-way independent sends of 10 to 1 000 µs; value-sequence pipelines over immutable
sequences; string building; hash-dependent structures built from fresh identity keys inside a pure
send (F-34.3-191's shape), whose digest carries the hash facts of the pairs it compares, never a
hash value; sends that signal, handled in the issuing frame, and sends a guard drops after a long
prefix; sends with block arguments of admissible and inadmissible manifests; the corpus's own pure
methods sampled by their selectors."
Class {
	#name : #Level0Workload,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #seed ],
	#category : 'Conformance-LevelZero'
}

{ #category : #'instance creation' }
Level0Workload class >> seed: anInteger [
	"The workload of seed anInteger, a value: the same seed is the same workload."
	^ self basicNew
		setSeed: anInteger;
		complete
]

{ #category : #initialization }
Level0Workload >> setSeed: anInteger [
	seed := anInteger
]

{ #category : #accessing }
Level0Workload >> seed [
	^ seed
]

{ #category : #running }
Level0Workload >> sizes [
	"The seeded sizes of the kernels: two Integers between 100 and 299."
	^ Array
		with: 100 + (seed * 37 \\ 100)
		with: 200 + (seed * 53 \\ 100)
]

{ #category : #running }
Level0Workload >> run [
	"The kernels' results, in order: each a pure send, both issued before either result is
	observed (WS-D8.2 adds F.3's kernels)."
	| sizes first second |
	sizes := self sizes.
	first := Level0Fixture sumTo: (sizes at: 1).
	second := Level0Fixture new sumTo: (sizes at: 2).
	^ Array with: first with: second
]

{ #category : #running }
Level0Workload >> digest [
	"A run's digest: its results' printStrings, space-separated (F.3)."
	^ self run
		inject: ''
		into: [ :text :each | text isEmpty ifTrue: [ each printString ] ifFalse: [ text , ' ' , each printString ] ]
]
