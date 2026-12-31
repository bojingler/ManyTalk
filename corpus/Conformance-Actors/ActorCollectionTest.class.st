"What an actor holds, and until when (§4.12.4, ""Actors as roots"" and ""Collection of actors""; §15.7,
§15.8; ADR-023 D.4 and its amendment of 2026-12-26; the administrator's decisions D47 and D222). An
actor is a root until its termination or until it is collected as an actor that nothing can reach. In
each test the receiver of an actor holds the only reference to an object of a shared region, and the
test's process has a weak reference to that object. A forced collection leaves the weak reference as
it is while the actor is a root, and clears it afterwards.

- F-34.3-845: an idle actor stays while a variable holds its reference, or its control handle.
- F-34.3-846: an actor that nobody holds stays while its turn waits on a future.
- F-34.3-847: two idle actors that hold only each other are collected together. They stay while one of
  them is held.
- F-34.3-327: from its termination an actor holds nothing, though its control handle is held.
- F-34.3-860: letting an actor go loses no request that it has accepted.
- F-34.3-861: a weak read that yields an object with the only reference to an idle actor has reached
  the actor again: it accepts a request and has its state. Several processes read, each its own object,
  while another one forces collections without a pause.
- The arrangements that docs/maintain/conformance.md states: an actor alone, one that holds its own reference, a
  chain and a ring of three.

F-34.3-844, an actor created by transfer, waits for that form of creation.

An idle actor is one whose last turn has ended, which can be after the reply to the request that the
turn served: a test waits for the actor's record in RuntimeDiagnostics actors to say so
(waitUntilIdle:). The runtime is done with the turn's message a moment later still, so a test that
expects a clear forces collections until it finds it (collectUntilCleared:in:). The actors are made
by methods that have returned, with restricted Level 0's candidacy off, so that neither a frame nor a
speculative attempt keeps a reference (ADR-022 D.5)."
Class {
	#name : #ActorCollectionTest,
	#superclass : #ConformanceActorCase,
	#category : 'Conformance-Actors'
}

{ #category : #support }
ActorCollectionTest >> uniqueName: aString [
	"A name that no actor of an earlier run of the test has."
	^ aString , ' ' , (Array new: 1) identityHash printString , ' '
]

{ #category : #support }
ActorCollectionTest >> keeperNamed: aName at: index of: aWeakArray [
	"The control handle of a fresh actor named aName. Its receiver holds the only reference to a fresh
	object of a shared region, with index as its one element, to which slot index of aWeakArray refers.
	Its init turn has ended."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| kept control |
		kept := SharedRegion create allocateDuring: [ Array with: index ].
		aWeakArray at: index put: kept.
		control := Actor
			spawn: ConformanceStateKeepingActor
			with: (ActorSpec build: [ :spec | spec name: aName; arguments: kept ]).
		self settle: control reference.
		control ]
]

{ #category : #support }
ActorCollectionTest >> keepersNamed: aName peers: indices of: aWeakArray [
	"One keeper for each element of indices, named aName with its position. Each holds the reference of
	the keeper at the position that the element names, or none for nil. The first one's reference;
	nothing else holds one once this method has returned."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| references |
		references := (1 to: indices size) collect: [ :i |
			(self keeperNamed: aName , i printString at: i of: aWeakArray) reference ].
		indices doWithIndex: [ :peer :i |
			peer isNil ifFalse: [ (references at: i) send: #remember: with: (references at: peer) ] ].
		references do: [ :each | self settle: each ].
		references first ]
]

{ #category : #support }
ActorCollectionTest >> waitUntilIdle: aName [
	"Wait until the actor named aName has no active turn and no accepted message, or is gone."
	self waitUntil: [
		| rows |
		rows := RuntimeDiagnostics actors select: [ :row | (row at: 1) = aName ].
		rows allSatisfy: [ :row | (row at: 3) isNil and: [ (row at: 4) = 0 ] ] ]
]

{ #category : #waiting }
ActorCollectionTest >> waitUntil: aBlock [
	"As my superclass, with waitUntil:looks:."
	self waitUntil: aBlock looks: 20000
]

{ #category : #waiting }
ActorCollectionTest >> waitUntil: aBlock looks: anInteger [
	"Look anInteger times whether aBlock answers true, and let others run between two looks. A worker's
	thread can be off its processor for longer than that takes, so afterwards sleep between two looks,
	for up to five seconds."
	| deadline |
	1 to: anInteger do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	deadline := SystemClock monotonicMillis + 5000.
	[ SystemClock monotonicMillis < deadline ] whileTrue: [
		aBlock value ifTrue: [ ^ self ].
		SystemClock sleepMillis: 1 ].
	self fail: 'the awaited condition never held'
]

{ #category : #support }
ActorCollectionTest >> assertHeld: index in: aWeakArray [
	"The object of the keeper at index is there: its weak reference is not cleared, and it holds index."
	| kept |
	kept := aWeakArray at: index.
	self assert: kept notNil description: 'object ' , index printString , ' was cleared while its actor is a root'.
	self assert: index equals: (kept at: 1)
]

{ #category : #support }
ActorCollectionTest >> collectAFewTimes [
	3 timesRepeat: [
		Processor yield.
		RuntimeDiagnostics collectGarbage ]
]

{ #category : #support }
ActorCollectionTest >> collectUntilCleared: indices in: aWeakArray [
	"Force collections until one of the slots reads as cleared."
	self
		waitUntil: [
			RuntimeDiagnostics collectGarbage.
			indices anySatisfy: [ :each | (aWeakArray at: each) isNil ] ]
		looks: 200
]

{ #category : #support }
ActorCollectionTest >> collectUntilAllCleared: indices in: aWeakArray [
	"Force collections until every one of the slots reads as cleared."
	indices do: [ :each | self collectUntilCleared: { each } in: aWeakArray ]
]

{ #category : #tests }
ActorCollectionTest >> testAnIdleActorStaysWhileItsReferenceOrItsControlHandleIsHeld [
	<conforms: 'F-34.3-845'>
	| weak name var reference var control |
	"§34.3 'an idle actor of which another process holds only an actor reference, and one of which it
	holds only a control handle, each in a variable that it still reads afterwards …: a weak reference
	to either object not being cleared by a forced collection'. Once the variables let go, both are."
	weak := WeakArray new: 2.
	name := self uniqueName: 'held845'.
	reference := (self keeperNamed: name , '1' at: 1 of: weak) reference.
	control := self keeperNamed: name , '2' at: 2 of: weak.
	self waitUntilIdle: name , '1'.
	self waitUntilIdle: name , '2'.
	self collectAFewTimes.
	self assertHeld: 1 in: weak.
	self assertHeld: 2 in: weak.
	self assert: #accepting equals: reference state.
	self assert: #accepting equals: control state.
	reference := nil.
	control := nil.
	self collectUntilAllCleared: #(1 2) in: weak
]

{ #category : #support }
ActorCollectionTest >> startWaiting: aName on: aFuture of: aWeakArray into: aStorage [
	"A keeper named aName whose turn waits on aFuture; nothing holds its reference afterwards."
	RuntimeDiagnostics withoutLevelZeroDo: [
		(self keeperNamed: aName at: 1 of: aWeakArray) reference
			send: #waitOn:thenWriteInto: with: aFuture with: aStorage ].
	self waitUntil: [ self isProcessNamed: aName waitingOn: #future ]
]

{ #category : #tests }
ActorCollectionTest >> testAnActorThatNobodyHoldsStaysWhileItsTurnWaits [
	<conforms: 'F-34.3-846'>
	| weak name flag gate answer |
	"§34.3 'an actor to which nobody holds a reference or a control handle and whose active turn waits
	on a future …: a weak reference to that object not being cleared by a forced collection, and the
	turn completing once the future does': the turn then reads the object. With the turn ended nothing
	keeps the actor."
	weak := WeakArray new: 1.
	name := self uniqueName: 'waiting846'.
	flag := self newFlag.
	answer := SharedStorage size: 1 initial: nil.
	gate := [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #opened ] future.
	self startWaiting: name on: gate of: weak into: answer.
	self collectAFewTimes.
	self assertHeld: 1 in: weak.
	self assert: (answer at: 1) isNil.
	flag at: 1 put: 1.
	self waitUntil: [ (answer at: 1) notNil ].
	self assert: 1 equals: (answer at: 1).
	self assert: gate value == #opened.
	self waitUntilIdle: name.
	self collectUntilAllCleared: #(1) in: weak
]

{ #category : #tests }
ActorCollectionTest >> testTwoIdleActorsThatHoldOnlyEachOtherAreCollectedTogether [
	<conforms: 'F-34.3-847'>
	| weak name var first |
	"§34.3 'two idle actors with no accepted message that hold only each other’s actor references, and
	to which nobody else holds a reference or a control handle …: the weak references to both objects
	reading as cleared after a forced collection'. While the test holds one of them neither goes. Then
	the collection that clears one has cleared both: §4.12.4's table lets neither go alone."
	weak := WeakArray new: 2.
	name := self uniqueName: 'pair847'.
	first := self keepersNamed: name peers: #(2 1) of: weak.
	self waitUntilIdle: name , '1'.
	self waitUntilIdle: name , '2'.
	self collectAFewTimes.
	self assertHeld: 1 in: weak.
	self assertHeld: 2 in: weak.
	self assert: #accepting equals: first state.
	first := nil.
	self collectUntilCleared: #(1 2) in: weak.
	self assert: (weak at: 1) isNil.
	self assert: (weak at: 2) isNil
]

{ #category : #tests }
ActorCollectionTest >> testATerminatedActorHoldsNothing [
	<conforms: 'F-34.3-327'>
	| weak control |
	"§34.3 'an actor whose termination has been established and whose receiver held the only reference to
	an object of a shared region: a weak reference of another process to that object reading as cleared
	after a forced collection' (§15.8). The test holds the control handle all the time: before the
	termination the object is held."
	weak := WeakArray new: 1.
	control := self keeperNamed: (self uniqueName: 'terminated327') at: 1 of: weak.
	self collectAFewTimes.
	self assertHeld: 1 in: weak.
	control close.
	self waitUntil: [ control reference isTerminated ].
	self collectUntilAllCleared: #(1) in: weak.
	self assert: #terminated equals: control state
]

{ #category : #tests }
ActorCollectionTest >> testTheArrangementsThatTheStatementNames [
	"The arrangements of idle actors that ManyTalk states its collection covers (docs/maintain/conformance.md, the
	implementation paths; §4.12.4's table), beside the two of F-34.3-847: one actor alone, one that holds
	its own reference, a chain of three, of which each of the last two is held by the one before, and a
	ring of three."
	#(#('alone' #(nil)) #('itself' #(1)) #('chain' #(2 3 nil)) #('ring' #(2 3 1))) do: [ :arrangement |
		| weak name peers |
		peers := arrangement at: 2.
		weak := WeakArray new: peers size.
		name := self uniqueName: (arrangement at: 1).
		self keepersNamed: name peers: peers of: weak.
		1 to: peers size do: [ :i | self waitUntilIdle: name , i printString ].
		self collectUntilAllCleared: (1 to: peers size) in: weak ]
]

{ #category : #support }
ActorCollectionTest class >> requestAndLetGo: aName into: aStorage [
	"The future of a request to a fresh actor, of which nothing holds a reference or a handle once this
	method has returned. The request was accepted behind the init turn; its turn writes into aStorage at
	its end."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| kept |
		kept := SharedRegion create allocateDuring: [ Array with: 41 ].
		(Actor
			spawn: ConformanceStateKeepingActor
			with: (ActorSpec build: [ :spec | spec name: aName; arguments: kept ])) reference
				request: #countInto: with: aStorage ]
]

{ #category : #tests }
ActorCollectionTest >> testARequestRunsToItsEndAlthoughNobodyHoldsTheActor [
	<conforms: 'F-34.3-860'>
	"§34.3 'an actor that is sent a request and to which every reference and handle is then given up,
	whatever collections occur: the turn of the request running to its end, and the future completing
	with its result': no collection forced, one at once, several while the turns run, and one per yield."
	#(#(0 0) #(1 0) #(5 0) #(5 1)) do: [ :each |
		| cell answer |
		cell := SharedStorage size: 1 initial: nil.
		answer := ActorCollectionTest requestAndLetGo: (self uniqueName: 'request860') into: cell.
		(each at: 1) timesRepeat: [
			RuntimeDiagnostics collectGarbage.
			(each at: 2) timesRepeat: [ Processor yield ] ].
		self assert: 42 equals: answer value.
		self assert: 42 equals: (cell at: 1) ]
]

{ #category : #support }
ActorCollectionTest class >> hideActorIn: aWeakArray [
	"A fresh object that holds the only reference to a fresh actor, idle since its init turn, whose state
	counts from 0. Slot 1 of aWeakArray refers to the object, and nothing else but this method's sender
	reaches it."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| kept reference holder |
		kept := SharedRegion create allocateDuring: [ Array with: 0 ].
		reference := (Actor
			spawn: ConformanceStateKeepingActor
			with: (ActorSpec build: [ :spec | spec name: 'hidden861'; arguments: kept ])) reference.
		(reference request: #yourself) value.
		holder := Array with: reference.
		aWeakArray at: 1 put: holder.
		holder ]
]

{ #category : #support }
ActorCollectionTest class >> askThrough: aWeakArray [
	"One weak read. nil when it answers what a cleared weak reference answers. Otherwise what the actor
	answers that the object read designates, asked to count on: an Integer, or the class name of the
	error, which no actor that can be reached gives."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| holder |
		holder := aWeakArray at: 1.
		holder isNil
			ifTrue: [ nil ]
			ifFalse: [
				[ ((holder at: 1) request: #count) value ]
					on: Error
					do: [ :e | e return: e class name ] ] ]
]

{ #category : #support }
ActorCollectionTest class >> readUntilCleared: rounds [
	"A reader's work, rounds times: hide an actor, then read and ask again and again until the weak
	reference reads as cleared. The first read comes while the reader still holds the object, so that it
	yields wherever collections fall. Afterwards the reader holds nothing between two reads and lets
	others run, a different number of times in each. Answers { reads that yielded. what was wrong }."
	| var yielded wrong |
	yielded := 0.
	wrong := OrderedCollection new.
	1 to: rounds do: [ :round |
		| var count var answer var holder weak |
		weak := WeakArray new: 1.
		holder := self hideActorIn: weak.
		count := 0.
		[ (answer := self askThrough: weak) isNil ] whileFalse: [
			(holder notNil and: [ holder size ~= 1 ]) ifTrue: [ wrong add: 'another object' ].
			holder := nil.
			count := count + 1.
			yielded := yielded + 1.
			answer = count ifFalse: [ wrong add: { round. count. answer } printString ].
			"The collecting process may get no processor for that long: then the reader collects itself."
			count > 20000 ifTrue: [ RuntimeDiagnostics collectGarbage ].
			count > 20200 ifTrue: [ wrong add: 'never cleared'. weak at: 1 put: nil ].
			count + round \\ 5 timesRepeat: [ Processor yield ] ].
		(self askThrough: weak) isNil ifFalse: [ wrong add: 'yielded after a cleared read' ] ].
	^ { yielded. wrong asArray printString } asReadOnlyCopy
]

{ #category : #tests }
ActorCollectionTest >> testAWeakReadNeverYieldsAWayToACollectedActor [
	<conforms: 'F-34.3-861'>
	| flag collector readers |
	"§34.3 'a weak reference to an object that holds the only actor reference to an idle actor, read
	after the object has become unreachable, whatever collections occur: the read answering what a
	cleared weak reference answers; or yielding the object, a request then sent through its reference
	being accepted and its turn finding the state of the actor as the last turn left it. Never a yielded
	object whose reference designates an actor that accepts no message' (§4.12.4, 'Reached again').
	Each reader goes on until a collection has cleared its reference, so both outcomes occur in every
	round. With eight workers a reader's reads yield more than a thousand times, with collections between
	them."
	flag := self newFlag.
	collector := [
		| var count |
		count := 0.
		[ (flag at: 1) = 0 ] whileTrue: [
			RuntimeDiagnostics collectGarbage.
			count := count + 1.
			Processor yield ].
		count ] future.
	readers := (1 to: 6) collect: [ :i | [ ActorCollectionTest readUntilCleared: 12 ] future ].
	readers do: [ :each |
		| seen |
		seen := each value.
		self assert: '#()' equals: (seen at: 2).
		self assert: (seen at: 1) >= 12 ].
	flag at: 1 put: 1.
	self assert: collector value > 0
]
