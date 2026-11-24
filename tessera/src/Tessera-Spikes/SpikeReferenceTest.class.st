"Spike (b) of TM0, as tests: a remote object outside its home is a reference value (SpikeReference) that crosses actors and shared cells, is == to every reference with the same fields, answers what Object defines itself and forwards everything else to its home through SpikeRouter's registry; the home converts a resident in its answer to its reference and so refuses a home-private object at the boundary; an answer may travel on a queue the caller provides; and an actor spawned by a class-side initialize is alive in the image, which, run from the files, means it survived the project's load step and the build."
Class {
	#name : #SpikeReferenceTest,
	#superclass : #TestCase,
	#category : 'Tessera-Spikes'
}

{ #category : #fixtures }
SpikeReferenceTest >> anUnroutedReference [
	"A reference to a home no router knows: any send it forwarded would fail."
	^ SpikeReference oid: #[255 255 255 255 255 255 255 255 0 0 0 0 0 0 0 1] timeline: 1
]

{ #category : #fixtures }
SpikeReferenceTest >> homeKeyed: aKey [
	"A home actor registered with the router under aKey."
	| home |
	home := (Actor spawn: SpikeRefHome with: (ActorSpec build: [ :spec | spec arguments: aKey ])) reference.
	SpikeRouter register: home key: aKey.
	^ home
]

{ #category : #fixtures }
SpikeReferenceTest >> rootOfHomeKeyed: aKey [
	^ ((self homeKeyed: aKey) request: #rootReference) observation value
]

{ #category : #tests }
SpikeReferenceTest >> testAHomePrivateObjectIsRefusedAtTheBoundary [
	| root |
	root := self rootOfHomeKeyed: 102.
	self should: [ root privatePart ] raise: BoundaryViolation
]

{ #category : #tests }
SpikeReferenceTest >> testAReferenceCrossesActorsAndSharedCells [
	| reference log cell |
	reference := self anUnroutedReference.
	log := (Actor spawn: SpikeLog) reference.
	self assert: (log request: #propose: with: reference) observation value equals: 1.
	cell := SharedStorage size: 1 initial: nil.
	cell at: 1 put: reference.
	self assert: (cell at: 1) == reference
]

{ #category : #tests }
SpikeReferenceTest >> testAnActorOfTheLoadStepIsAlive [
	self assert: (SpikeRouter loadStepLog request: #size) observation value equals: 0
]

{ #category : #tests }
SpikeReferenceTest >> testAnAnswerTravelsOnTheCallersQueue [
	| home root queue |
	home := self homeKeyed: 103.
	root := (home request: #rootReference) observation value.
	queue := SharedQueue new: 1.
	home send: #query:arguments:oid:replyTo: withArguments: { #count. #(). root oid. queue reference }.
	self assert: queue next equals: 5
]

{ #category : #tests }
SpikeReferenceTest >> testInheritedSelectorsAnswerLocally [
	| reference |
	reference := self anUnroutedReference.
	self assert: reference class == SpikeReference.
	self deny: reference isNil.
	self assert: reference yourself == reference.
	self assert: reference printString equals: 'a SpikeReference'
]

{ #category : #tests }
SpikeReferenceTest >> testReferencesAreValuesComparedByTheirFields [
	| a b |
	a := SpikeReference oid: #[0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 1] timeline: 1.
	b := SpikeReference oid: #[0 0 0 0 0 0 0 1 0 0 0 0 0 0 0 1] timeline: 1.
	self assert: a == b.
	self assert: a hash = b hash.
	self deny: a == (SpikeReference oid: a oid timeline: 2)
]

{ #category : #tests }
SpikeReferenceTest >> testSendsAreForwardedToTheHome [
	| root |
	root := self rootOfHomeKeyed: 101.
	self assert: root class == SpikeReference.
	self assert: root homeKey equals: 101.
	self assert: root count equals: 5.
	self assert: root next class == SpikeReference description: 'a resident in the answer leaves as its reference'.
	self assert: root next count equals: 3.
	self assert: root next == root next
]
