"Fixture of TransactionTest's code-change tests (spec §28.3, §16.3; ADR-019 B.10): a class-side
method probe whose code a test replaces while a transaction runs — install: puts the method of
answerOld or answerNew under the selector probe, a code modification that advances the
code-modification epoch and dooms every open attempt —, and a var class variable Released, the
flag that spinUntilReleased polls in an inlined loop without a send (a read of the binding and a
backward jump per iteration), written by released: outside transactions; since WS-T2.2 the
loop's reads of the binding are read-set entries, so the release itself retries a spinning
attempt (ADR-019 D.3, D.7). restore puts answerOld back once a test is done and waits for the
change notifier's turns."
Class {
	#name : #TransactionCodeChangeFixture,
	#superclass : #IdentityObject,
	#classVars : [ 'var Released' ],
	#category : 'Kernel-Tests'
}

{ #category : #'class initialization' }
TransactionCodeChangeFixture class >> initialize [
	Released := false
]

{ #category : #accessing }
TransactionCodeChangeFixture class >> released: aBoolean [
	"The flag's writer (ADR-014 §6): outside transactions."
	Released := aBoolean
]

{ #category : #probing }
TransactionCodeChangeFixture class >> probe [
	"Replaced at run time by install:."
	^ #old
]

{ #category : #probing }
TransactionCodeChangeFixture class >> answerOld [
	^ #old
]

{ #category : #probing }
TransactionCodeChangeFixture class >> answerNew [
	^ #new
]

{ #category : #probing }
TransactionCodeChangeFixture class >> install: aSelector [
	"Install the class-side method aSelector under the selector probe: a code modification."
	self class addSelector: #probe withMethod: self class >> aSelector
]

{ #category : #probing }
TransactionCodeChangeFixture class >> restore [
	"Install answerOld under probe again and wait for the change notifier's turns of the
	installs (SystemChangeNotifier flush): a turn left running ends inside a later test, at a
	point that differs with Level 0 on and off, and shows in that test's pass trace when the
	test is traced (conformance/level0-trace-tests.toml, ADR-022 N.2)."
	self install: #answerOld.
	SystemChangeNotifier flush
]

{ #category : #probing }
TransactionCodeChangeFixture class >> spinUntilReleased [
	"Arrive at #spinning, then loop without a send until Released is true, and answer
	#released."
	Checkpoint reach: #spinning.
	[ Released ] whileFalse.
	^ #released
]
