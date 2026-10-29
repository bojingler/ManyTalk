"F-34.3-191, 'identity hash observed inside a speculative attempt, then validated at acceptance'
(spec §34.3, §2.2, §2.4; ADR-022 F.5 (a), B.2, C.5), its sunit leg, under both executors and over
seeds: the candidate send hashedStructuresOf: 64 — a class-side method whose loops allocate 64
fresh identity keys, an IdentitySet and an IdentityDictionary keyed by them (their buckets chosen by
the keys' identity hashes) and the hashes it observed — runs as a speculative attempt on a helper
worker; its result is a deferred reference until the next barrier, the read of RuntimeDiagnostics
levelZero (a diagnostics primitive, E.1 row 12), resolves it. Accepted, every key is found in both
structures, each key's identityHash is the hash observed inside the attempt, and the structures hold
exactly the keys: the hash an attempt observes is definitive (§2.2) and every hash-dependent
decision it made stands (§2.4). Without manytalk --level0 the test skips. The code-modification
epoch is moved first — a method installed into the class and removed again — so that the
predictor's record of the method starts afresh in every seed (H.2: reset with the epoch). Written by
WS-L1.1 before WS-D8.1's skeletons of the row merge; their other legs need WS-L1.2's holds."
Class {
	#name : #LevelZeroHashTest,
	#superclass : #TestCase,
	#category : 'Conformance-LevelZero'
}

{ #category : #fixtures }
LevelZeroHashTest class >> hashedStructuresOf: anInteger [
	"anInteger fresh identity keys (one-element Arrays), an IdentitySet and an IdentityDictionary
	keyed by them and the identity hashes observed while building them: { keys. set. dictionary.
	hashes }. Inside an attempt everything it allocates is the attempt's own (ADR-022 B.2)."
	| keys set dictionary hashes |
	keys := (1 to: anInteger) collect: [ :i | Array with: i ].
	set := IdentitySet new.
	dictionary := IdentityDictionary new.
	keys do: [ :each |
		set add: each.
		dictionary at: each put: each first ].
	hashes := keys collect: [ :each | each identityHash ].
	^ Array with: keys with: set with: dictionary with: hashes
]

{ #category : #running }
LevelZeroHashTest >> moveTheEpoch [
	"A method installed into the class and removed again: the code-modification epoch moves twice,
	and every worker's predictor records start afresh (ADR-022 H.2)."
	| method |
	method := Compiler
		compile: 'level0EpochProbe
	"Installed and removed by LevelZeroHashTest >> moveTheEpoch."
	^ nil'
		in: self class class
		classified: #probing.
	self class class addSelector: #level0EpochProbe withMethod: method.
	self class class removeSelector: #level0EpochProbe
]

{ #category : #counts }
LevelZeroHashTest >> count: aSymbol in: aRecord [
	"The field aSymbol of a RuntimeDiagnostics levelZero record (ADR-022 N.1's order)."
	^ aRecord at: (#(#mode #candidates #attempts #accepted #dropped #droppedByGuard
		#droppedByException #droppedByEpoch #droppedByCancellation #droppedByPressure #helped
		#waited #rewinds #suppressed #liveAttempts) indexOf: aSymbol)
]

{ #category : #tests }
LevelZeroHashTest >> testTheHashObservedInsideAnAttemptIsTheHashAfterAcceptance [
	| before answer after keys set dictionary hashes |
	RuntimeDiagnostics levelZeroMode == #restricted ifFalse: [
		^ self skip: 'needs manytalk --level0 (ADR-022 A.1)' ].
	self moveTheEpoch.
	before := RuntimeDiagnostics levelZero.
	answer := self class hashedStructuresOf: 64.
	after := RuntimeDiagnostics levelZero.
	self assert: (self count: #attempts in: after) - (self count: #attempts in: before) >= 1.
	self assert: (self count: #accepted in: after) - (self count: #accepted in: before) >= 1.
	keys := answer at: 1.
	set := answer at: 2.
	dictionary := answer at: 3.
	hashes := answer at: 4.
	self assert: keys size equals: 64.
	self assert: set size equals: 64.
	self assert: dictionary size equals: 64.
	keys doWithIndex: [ :each :i |
		self assert: each identityHash equals: (hashes at: i).
		self assert: (set includes: each).
		self assert: (dictionary at: each) equals: i ]
]
