"Fixture of TestRunnerTest's legs about a test that ends inside OwnedRegion allocateDuring: with a
region that admits no allocation (spec §4.12.2, §4.17; ADR-018's notes of slice WS-RG): the
handlers that record its outcome run on its stack, under its selection. Each test passes when
TestRunnerFixture is not armed — which is how manytalk test meets it — and, when TestRunnerTest arms
it, ends in its own way inside a region it sealed, or inside one it handed over to an actor.
testSignalsTheErrorItWasGiven signals the exception signalling: gave it, for SelectedRegionTest."
Class {
	#name : #TestRunnerRegionFixture,
	#superclass : #TestCase,
	#instVars : [ 'error' ],
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
TestRunnerRegionFixture >> whenArmedInASealedRegion: aBlock [
	"When TestRunnerFixture is armed, evaluate aBlock with a region selected that a unit seals."
	| region |
	TestRunnerFixture isArmed ifFalse: [ ^ self ].
	region := OwnedRegion create.
	region allocateDuring: [
		TransferUnit define: region.
		aBlock value ]
]

{ #category : #fixture }
TestRunnerRegionFixture >> whenArmedInARegionHandedOver: aBlock [
	"When TestRunnerFixture is armed, evaluate aBlock with a region selected that went to an actor."
	| region receiver arguments |
	TestRunnerFixture isArmed ifFalse: [ ^ self ].
	receiver := (Actor spawn: ActorTestRecorder with: (ActorSpec build: [ :spec |
		spec name: 'receiver'; arguments: (SharedStorage size: 8 initial: 0) ])) reference.
	arguments := Array new: 1.
	region := OwnedRegion create.
	region allocateDuring: [ | root |
		root := Array with: #payload.
		arguments at: 1 put: (TransferArgument root: root unit: (TransferUnit define: region)).
		receiver send: #receive: withArguments: arguments.
		aBlock value ]
]

{ #category : #fixture }
TestRunnerRegionFixture >> signalling: anException [
	error := anException
]

{ #category : #tests }
TestRunnerRegionFixture >> testSignalsTheErrorItWasGiven [
	error isNil ifFalse: [ error signal ]
]

{ #category : #tests }
TestRunnerRegionFixture >> testAssertsInASealedRegionWhenArmed [
	self whenArmedInASealedRegion: [ self assert: false description: 'the assertion''s text' ]
]

{ #category : #tests }
TestRunnerRegionFixture >> testComparesInASealedRegionWhenArmed [
	self whenArmedInASealedRegion: [ self assert: 3 equals: 4 ]
]

{ #category : #tests }
TestRunnerRegionFixture >> testErrsInASealedRegionWhenArmed [
	self whenArmedInASealedRegion: [ #(1 2) at: 7 ]
]

{ #category : #tests }
TestRunnerRegionFixture >> testExpectsInASealedRegionWhenArmed [
	self whenArmedInASealedRegion: [ self should: [ 3 ] raise: ZeroDivide ]
]

{ #category : #tests }
TestRunnerRegionFixture >> testSkipsInASealedRegionWhenArmed [
	self whenArmedInASealedRegion: [ self skip: 'the skip''s text' ]
]

{ #category : #tests }
TestRunnerRegionFixture >> testComparesInARegionHandedOverWhenArmed [
	self whenArmedInARegionHandedOver: [ self assert: 3 equals: 4 ]
]

{ #category : #tests }
TestRunnerRegionFixture >> testErrsInARegionHandedOverWhenArmed [
	self whenArmedInARegionHandedOver: [ #(1 2) at: 7 ]
]
