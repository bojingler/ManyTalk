"I am a deterministic generator of 64-bit Integers, splitmix64 (Steele, Lea and Flood, 2014): the same seed gives the same sequence in every image and under both executors, so that a simulated run whose faults I decide replays from its seed (the TESSERA session's TM2 design: a seed drives faults, not the scheduler). next answers the next 64-bit value, nextBelow: an Integer in [0, n), chance:outOf: whether an event of that probability happens. I am no source of entropy: a simulation and a test give me their seed, and a node's loop, which draws its election timeouts from me, seeds me from the operating system's (TesseraNodeLoop newRandom)."
Class {
	#name : #TesseraSeededRandom,
	#superclass : #IdentityObject,
	#instVars : [ 'state' ],
	#category : 'Tessera-Simulation'
}

{ #category : #constants }
TesseraSeededRandom class >> mask [
	^ 16rFFFFFFFFFFFFFFFF
]

{ #category : #'instance creation' }
TesseraSeededRandom class >> seed: anInteger [
	^ self new setSeed: anInteger
]

{ #category : #generating }
TesseraSeededRandom >> chance: aNumerator outOf: aDenominator [
	"Whether an event of probability aNumerator / aDenominator happens this time."
	^ (self nextBelow: aDenominator) < aNumerator
]

{ #category : #generating }
TesseraSeededRandom >> next [
	"splitmix64's next output."
	| mask var z |
	mask := self class mask.
	state := state + 16r9E3779B97F4A7C15 bitAnd: mask.
	z := state.
	z := ((z bitXor: (z bitShift: -30)) * 16rBF58476D1CE4E5B9) bitAnd: mask.
	z := ((z bitXor: (z bitShift: -27)) * 16r94D049BB133111EB) bitAnd: mask.
	^ z bitXor: (z bitShift: -31)
]

{ #category : #generating }
TesseraSeededRandom >> nextBelow: anInteger [
	"An Integer in [0, anInteger), anInteger positive."
	^ self next \\ anInteger
]

{ #category : #initialization }
TesseraSeededRandom >> setSeed: anInteger [
	state := anInteger bitAnd: self class mask
]
