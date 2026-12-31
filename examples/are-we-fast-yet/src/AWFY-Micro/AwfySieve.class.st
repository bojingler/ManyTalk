"The prime numbers up to 5000, by the sieve of Eratosthenes. Shows: loops that store into an Array.
Ported from Sieve.som of ""Are We Fast Yet"" (MIT; LICENSES.md)."
Class {
	#name : #AwfySieve,
	#superclass : #AwfyBenchmark,
	#category : 'AWFY-Micro'
}

{ #category : #describing }
AwfySieve class >> benchmarkName [
	^ 'Sieve'
]

{ #category : #describing }
AwfySieve class >> measuredSize [
	^ 3000
]

{ #category : #running }
AwfySieve >> benchmark [
	| flags |
	flags := Array new: 5000 withAll: true.
	^ self sieve: flags size: 5000
]

{ #category : #running }
AwfySieve >> verifyResult: result [
	^ result = 669
]

{ #category : #private }
AwfySieve >> sieve: flags size: size [
	| var primeCount |
	primeCount := 0.
	2 to: size do: [ :i |
		(flags at: i - 1) ifTrue: [
			| var k |
			primeCount := primeCount + 1.
			k := i + i.
			[ k <= size ] whileTrue: [
				flags at: k - 1 put: false.
				k := k + i ] ] ].
	^ primeCount
]
