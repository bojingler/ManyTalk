"The places in which the owner of a unit can hold a member that the root doesn't reach, one by one, and what the owner
and the new owner still get once the unit has gone (spec §4.17.4, §4.12.4). ConformanceTransferUnitTest has the rows of
§34.3. The last test makes graphs at random and compares the outcome with the rule, written down once more in a few lines
over numbers: no member goes unseen, no object that nobody holds refuses a transfer, and no weak reference is cleared
whose referent is held."
Class {
	#name : #ConformanceUnitHoldersTest,
	#superclass : #ConformanceTransferUnitCase,
	#category : 'Conformance-Transfer'
}

{ #category : #support }
ConformanceUnitHoldersTest class >> makeThenBlockOver: aSymbol in: aRegion [
	"A block of an activation that has ended. It has captured a stray if aSymbol is #stray, and otherwise another variable of
	that activation, whose stray a second block had captured."
	| other stray overStray overOther |
	other := #other.
	stray := self strayIn: aRegion.
	overStray := [ stray ].
	overOther := [ other ].
	^ aSymbol == #stray ifTrue: [ overStray ] ifFalse: [ overOther ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testABlockHoldsWhatItHasCaptured [
	#(#stray #other) with: #(#BoundaryViolation #accepted) do: [ :captured :expected |
		| region root block |
		region := OwnedRegion create.
		root := self rootIn: region.
		block := self class makeThenBlockOver: captured in: region.
		self assert: captured -> expected equals: captured -> (self send: root of: region).
		self deny: block value isNil ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> blocksBesideAStrayIn: aRegion [
	"Of an activation that has ended: a weak array with the stray that one of its variables designates, and two blocks that
	haven't captured that variable. The first answers its context, the second what the variables of its home designate."
	^ RuntimeDiagnostics withoutLevelZeroDo: [ self makeBlocksBeside: (self strayIn: aRegion) ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> makeBlocksBeside: aStray [
	| stray overStray other overOther |
	stray := aStray.
	other := #other.
	overStray := [ stray ].
	overOther := [ other ].
	overStray value == overOther value ifTrue: [ ^ nil ].
	^ { WeakArray with: aStray. [ thisContext ]. [ self variablesNear: thisContext ] }
]

{ #category : #support }
ConformanceUnitHoldersTest class >> variablesNear: aContext [
	"The names of the classes of what the variables of aContext's home designate."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		(1 to: 8) collect: [ :i | [ (aContext home tempAt: i) class name asSymbol ] on: Error do: [ :e | e return: #none ] ] ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheVariablesOfAnActivationThatHasEnded [
	"§28.1: a context keeps nothing alive that its activation held. But one that is still held, or that a block asks for
	when it runs, leads to them, and here a read is not refused yet. So a variable of an activation that has ended doesn't
	hold a stray, and answers nil once the stray has been left out. The context itself is as before."
	#(#context #block) do: [ :holder |
		| region root weak var made kept names |
		region := OwnedRegion create.
		root := self rootIn: region.
		made := self class blocksBesideAStrayIn: region.
		weak := made at: 1.
		kept := holder == #context ifTrue: [ (made at: 2) value ] ifFalse: [ made at: 3 ].
		made := nil.
		names := [ holder == #context ifTrue: [ self class variablesNear: kept ] ifFalse: [ kept value ] ].
		self assert: (names value includes: #Array).
		self assert: #accepted equals: (self send: root of: region).
		self deny: (names value includes: #Array).
		self assert: (names value includes: #Symbol).
		self assert: (weak at: 1) isNil ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> blockOfAKeeperOfAStrayIn: aRegion [
	"A block that doesn't use its receiver, which holds a stray and which nothing holds."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| keeper |
		keeper := ConformanceUnitKeeper new.
		keeper hold: (self strayIn: aRegion).
		keeper blockAskingForItsReceiver ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheReceiverThatABlockDoesNotUse [
	"§6.8.3: the block has not captured it, so it doesn't hold it. Its context still told who it was."
	| region root block |
	region := OwnedRegion create.
	root := self rootIn: region.
	block := self class blockOfAKeeperOfAStrayIn: region.
	self assert: #ConformanceUnitKeeper equals: block value.
	self assert: #accepted equals: (self send: root of: region).
	self assert: #UndefinedObject equals: block value
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheResultOfASettledChild [
	"Its handle holds the result: after the scope has ended, in the open scope, and where the scope keeps the handle for
	nextSettled. The result lies in the region, which was selected when the child was created."
	| region root var child |
	region := OwnedRegion create.
	root := self rootIn: region.
	region allocateDuring: [
		TaskScope run: [ :scope |
			child := scope fork: [ Array with: [ 3 ] ].
			scope join ] ].
	self assert: #BoundaryViolation equals: (self send: root of: region).
	self deny: child isNil.
	child := nil.
	self assert: #accepted equals: (self send: root of: region).
	#(#variable #scope) do: [ :holder |
		| inner top |
		inner := OwnedRegion create.
		top := self rootIn: inner.
		TaskScope run: [ :scope |
			| var handle |
			holder == #scope ifTrue: [ scope keepSettled ].
			inner allocateDuring: [
				handle := scope fork: [ Array with: [ 3 ] ].
				scope join ].
			holder == #scope ifTrue: [ handle := nil ].
			self assert: holder -> #BoundaryViolation equals: holder -> (self send: top of: inner).
			holder == #scope ifTrue: [ scope nextSettled ] ifFalse: [ self deny: handle isNil ].
			handle := nil.
			self assert: holder -> #accepted equals: holder -> (self send: top of: inner) ] ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheBindingsOfAProcess [
	| region root local dynamic |
	region := OwnedRegion create.
	root := self rootIn: region.
	local := ProcessLocal default: nil.
	dynamic := DynamicBinding default: nil.
	local value: (self class strayIn: region).
	self assert: #BoundaryViolation equals: (self send: root of: region).
	local value: nil.
	self
		assert: #BoundaryViolation
		equals: (dynamic value: (self class strayIn: region) during: [ self send: root of: region ]).
	self assert: #accepted equals: (self send: root of: region)
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAnExceptionThatIsBeingHandled [
	"Its key is a stray. The exception holds it as long as the handler runs."
	| region root |
	region := OwnedRegion create.
	root := self rootIn: region.
	self assert: #BoundaryViolation equals: ([ self class signalForAStrayIn: region ]
		on: KeyNotFound
		do: [ :e | e return: (self send: root of: region) ]).
	self assert: #accepted equals: (self send: root of: region)
]

{ #category : #support }
ConformanceUnitHoldersTest class >> signalForAStrayIn: aRegion [
	^ KeyNotFound signalFor: (self strayIn: aRegion)
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testWhatASupervisorGetsOfAnOffer [
	"A supervised producer offers a restart. Its exception holds a stray, and the description that the supervisor gets
	doesn't. So the unit goes."
	| receiver described |
	receiver := TransferReceiver new.
	described := SharedStorage size: 1 initial: nil.
	[ | region |
	region := OwnedRegion create.
	[ ConformanceUnitHoldersTest signalForAStrayIn: region ]
		withRestart: #goOn
		offering: #()
		do: [ nil ].
	TransferResult root: (region allocateDuring: [ Array with: #produced ]) unit: (TransferUnit define: region) ]
		futureTransferTo: receiver
		under: CapturePlan supervised.
	self assert: #produced equals: ([ (receiver claim) at: 1 ]
		on: RestartOffered
		do: [ :offered | described at: 1 put: offered offer description summary. offered answer: #goOn ]).
	self assert: #KeyNotFound equals: (described at: 1) className
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testRegisteredFootprintsYieldNothingThatWasLeftOut [
	"§4.12.4: a descriptor holds nothing. One crosses every boundary and answers the new owner what it covers. The
	registration over a stray ends with the transfer, and a subregion goes on without it. Of a member they stay."
	| descriptors receiver root |
	descriptors := SharedStorage size: 4 initial: nil.
	receiver := TransferReceiver new.
	[ | region top strayRange |
	region := OwnedRegion create.
	top := region allocateDuring: [ Array with: #root with: (Array new: 2) ].
	strayRange := region control registerRangeOf: (ConformanceTransferUnitCase strayIn: region) from: 1 length: 1.
	descriptors at: 1 put: strayRange.
	descriptors at: 2 put: (region control registerSubregionContaining: {
		top at: 2.
		ConformanceTransferUnitCase strayIn: region }).
	descriptors at: 3 put: (region control registerRangeOf: top from: 1 length: 1).
	descriptors at: 4 put: (FootprintDescriptor unionOf: { strayRange. descriptors at: 3 }).
	TransferResult root: top unit: (TransferUnit define: region) ] futureTransferTo: receiver.
	root := receiver claim.
	self assert: { false. true. true. false } equals: ((1 to: 4) collect: [ :i | (descriptors at: i) isValid ]).
	self assert: (descriptors at: 1) target isNil.
	self assert: 1 equals: (descriptors at: 2) parts size.
	self assert: (descriptors at: 2) parts first == (root at: 2).
	self assert: (descriptors at: 3) target == root
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAWeakReferenceThatLeadsOutOfTheUnit [
	"The weak reference would still yield its referent after the acceptance. So that is judged as any outgoing reference is,
	while something holds it. What nobody holds any more is no reason to refuse the unit, whether or not a collection has
	cleared the reference. A process that ends with its unit holds nothing."
	| var region var root var mine shared receiver |
	region := OwnedRegion create.
	mine := Array with: #mine.
	root := region allocateDuring: [ Array with: #root with: (WeakArray new: 1) ].
	(root at: 2) at: 1 put: mine.
	self assert: #BoundaryViolation equals: (self send: root of: region).
	self assert: ((root at: 2) at: 1) == mine.
	mine := nil.
	self assert: #accepted equals: (self send: root of: region).
	receiver := TransferReceiver new.
	[ TransferResult build: [ | own |
		own := OwnedRegion create allocateDuring: [ Array with: #mine ].
		{ WeakArray with: own. own isNil ifTrue: [ 1 ] ifFalse: [ 2 ] } ] ] futureTransferTo: receiver.
	root := receiver claim.
	self assert: { nil. 2 } equals: { (root at: 1) at: 1. root at: 2 }.
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: #root with: (WeakArray new: 1) ].
	shared := SharedRegion create allocateDuring: [ Array with: #shared ].
	(root at: 2) at: 1 put: shared.
	self assert: #accepted equals: (self send: root of: region).
	self assert: #shared equals: (shared at: 1)
]

{ #category : #support }
ConformanceUnitHoldersTest class >> unheld: aSymbol in: aRegion [
	"{ The root of aRegion. Something of the current process to keep. What the weak reference designates. } The reference is
	the root's or the process's, and it designates something that others may hold as well, which refers to storage of the
	process or to a stray."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| var root var thing var own |
		own := Array with: #own.
		aSymbol == #weakOfTheUnit ifTrue: [
			thing := (Array with: own) asReadOnlyCopy.
			root := aRegion allocateDuring: [ Array with: #root with: (WeakArray with: thing) ] ].
		aSymbol == #ephemeronOfTheUnit ifTrue: [
			thing := SharedRegion create allocateDuring: [ Array with: #key ].
			root := aRegion allocateDuring: [ Array with: #root with: (Ephemeron key: thing value: own) ] ].
		aSymbol == #weakOfTheOwner ifTrue: [
			thing := (Array with: (self strayIn: aRegion)) asReadOnlyCopy.
			root := aRegion allocateDuring: [ Array with: #root ].
			own := WeakArray with: thing ].
		{ root. own. thing } ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheOutcomeDoesNotDependOnACollection [
	"§4.17.4, collection independence. Whether somebody holds a read-only or a shared object no walk through the storage of
	one process can tell. If nobody does, a collection would clear the weak reference to it, and the unit goes with and
	without one. If this process holds it, the unit stays in both cases."
	#(#weakOfTheUnit #ephemeronOfTheUnit #weakOfTheOwner) do: [ :way |
		self times do: [ :time |
			#(false true) do: [ :isHeld |
				| region made root own thing |
				region := OwnedRegion create.
				made := self class unheld: way in: region.
				root := made at: 1.
				own := made at: 2.
				thing := isHeld ifTrue: [ made at: 3 ] ifFalse: [ nil ].
				made at: 3 put: nil.
				self
					assert: { way. time. isHeld. isHeld ifTrue: [ #BoundaryViolation ] ifFalse: [ #accepted ] }
					equals: { way. time. isHeld. self send: root of: region collecting: time }.
				way == #weakOfTheOwner ifTrue: [ self assert: isHeld equals: (own at: 1) notNil ].
				self deny: own isNil.
				self assert: isHeld equals: thing notNil ] ] ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> copyIn: aRegion behind: aSymbol [
	"{ The root of aRegion, which designates a read-only copy weakly. What leads to the copy and is no holder. The copy. }
	The copy refers to a stray. An object of the region that nobody holds refers to the copy, and is registered, or a
	variable of an activation that has ended has it."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| stray copy another something |
		stray := self strayIn: aRegion.
		copy := aRegion allocateDuring: [ { stray } asReadOnlyCopy ].
		another := aRegion allocateDuring: [ Array with: copy ].
		something := aSymbol == #registeredRange
			ifTrue: [ aRegion control registerRangeOf: another from: 1 length: 1 ]
			ifFalse: [ aSymbol == #registeredPart
				ifTrue: [ aRegion control registerSubregionContaining: { another } ]
				ifFalse: [ self endedActivationWith: another ] ].
		{ aRegion allocateDuring: [ Array with: #root with: (WeakArray with: copy) ]. something. copy } ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> endedActivationWith: anObject [
	| variable |
	variable := anObject.
	^ [ variable size. thisContext home ] value
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testWhatTheCollectorFollowsAndNobodyHolds [
	"§4.17.4, collection independence, §4.12.4: a registration and the variable of an activation that has ended hold
	nothing, though a collection keeps what they lead to. So a read-only copy that only they lead to keeps no unit
	back, with and without a collection. A variable of this process does."
	#(#registeredRange #registeredPart #endedActivation) do: [ :way |
		self times do: [ :time |
			#(false true) do: [ :isHeld |
				| region made root something copy |
				region := OwnedRegion create.
				made := self class copyIn: region behind: way.
				root := made at: 1.
				something := made at: 2.
				copy := isHeld ifTrue: [ made at: 3 ] ifFalse: [ nil ].
				made at: 3 put: nil.
				self
					assert: { way. time. isHeld. isHeld ifTrue: [ #BoundaryViolation ] ifFalse: [ #accepted ] }
					equals: { way. time. isHeld. self send: root of: region collecting: time }.
				self deny: something isNil.
				self assert: isHeld equals: copy notNil ] ] ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> rootIn: aRegion withEphemeronFor: aSymbol holder: anObject [
	"The key is one that others may hold as well, and the value is storage of the current process. anObject gets the key."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| own key |
		own := Array with: #own.
		key := aSymbol == #global
			ifTrue: [ ConformanceUnitKeeper ]
			ifFalse: [ SharedRegion create allocateDuring: [ Array with: #key ] ].
		(aSymbol == #sharedObject or: [ aSymbol == #sharedWeakArray ]) ifTrue: [ anObject at: 1 put: key ].
		aSymbol == #actor ifTrue: [ (anObject request: #hold: with: key) value ].
		aRegion allocateDuring: [ Array with: #root with: (Ephemeron key: key value: own) ] ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheKeyThatSomebodyElseMayHold [
	"§4.12.4: the ephemeron yields its value as long as somebody holds the key: a shared object, a weak array in a shared
	region, which keeps what it has, an actor, or a global variable. Shared storage has such a key as well, so what single processes hold does not tell."
	#(#nobody #sharedObject #sharedWeakArray #actor #global) do: [ :way |
		self times do: [ :time |
			| region root holder |
			region := OwnedRegion create.
			holder := way == #actor
				ifTrue: [ self actor ]
				ifFalse: [ SharedRegion create allocateDuring: [
					way == #sharedWeakArray ifTrue: [ WeakArray new: 1 ] ifFalse: [ Array new: 1 ] ] ].
			root := self class rootIn: region withEphemeronFor: way holder: holder.
			self
				assert: { way. time. way == #nobody ifTrue: [ #accepted ] ifFalse: [ #BoundaryViolation ] }
				equals: { way. time. self send: root of: region collecting: time }.
			(way == #sharedObject or: [ way == #sharedWeakArray ]) ifTrue: [ holder at: 1 put: nil ].
			way == #actor ifTrue: [ (holder request: #letGo) value ].
			(#(#sharedObject #sharedWeakArray #actor) includes: way) ifTrue: [
				self assert: { way. time. #accepted } equals: { way. time. self send: root of: region collecting: time } ] ] ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> designate: aWeakArray [
	"Aside from aWeakArray only the answer, a weak array as well, designates a read-only Array that refers to storage of the
	current process."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| copy |
		copy := (Array with: (Array with: #own)) asReadOnlyCopy.
		aWeakArray at: 1 put: copy.
		WeakArray with: copy ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTwoUnitsInOneMessage [
	"What has been found while the first was judged keeps nothing that decides about the second."
	self times do: [ :time |
		| first second roots weak outcome |
		first := OwnedRegion create.
		second := OwnedRegion create.
		roots := { self rootIn: first. second allocateDuring: [ Array with: (WeakArray new: 1) ] }.
		weak := self class designate: ((roots at: 2) at: 1).
		time == #never ifFalse: [ RuntimeDiagnostics collectGarbage ].
		outcome := [ self actor
			send: #receive:besides:
			with: (TransferArgument root: (roots at: 1) unit: (TransferUnit define: first))
			with: (TransferArgument root: (roots at: 2) unit: (TransferUnit define: second)).
			#accepted ]
				on: Error
				do: [ :e | e return: e class name asSymbol ].
		self assert: time -> #accepted equals: time -> outcome.
		self assert: 1 equals: weak size ]
]

{ #category : #support }
ConformanceUnitHoldersTest >> collectionsOfRefusalsWith: anArray in: aRegion root: aRoot [
	"How many collections come while a stray in a variable refuses aRegion twenty times. The root holds anArray."
	| stray before |
	(aRoot at: 2) at: 1 put: anArray.
	stray := self class strayIn: aRegion.
	before := RuntimeDiagnostics collections at: 1.
	20 timesRepeat: [ self assert: #BoundaryViolation equals: (self send: aRoot of: aRegion) ].
	self assert: 1 equals: stray size.
	^ (RuntimeDiagnostics collections at: 1) - before
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testARefusalThatIsCertainCostsNoCollection [
	"Weak references to shared and to read-only objects leave open who holds those. The refusal doesn't hang on them."
	| region root shared weak own none some |
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: #root with: (Array new: 1) ].
	shared := SharedRegion create allocateDuring: [ Array with: #shared ].
	weak := region allocateDuring: [ WeakArray with: shared ].
	own := WeakArray with: (Array with: 1) asReadOnlyCopy.
	none := self collectionsOfRefusalsWith: nil in: region root: root.
	some := self collectionsOfRefusalsWith: weak in: region root: root.
	self assert: some - none < 10 description: some printString , ' collections, and ' , none printString , ' without the weak reference'.
	self assert: 1 equals: own size.
	self assert: #shared equals: (shared at: 1)
]

{ #category : #support }
ConformanceUnitHoldersTest class >> failWithAStrayIn: aRegion [
	"One of my variables holds a stray while the handlers of the error run."
	| stray overStray |
	stray := self strayIn: aRegion.
	overStray := [ stray ].
	1 / 0.
	^ overStray value
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAroundAnError [
	"While a handler runs, the activations at the signal do too. They have ended once it has unwound or tried again, and an
	exception that is kept then doesn't hold what their variables held."
	| var region var root var tries var first second kept text |
	region := OwnedRegion create.
	root := self rootIn: region.
	tries := 0.
	first := nil.
	second := [
		tries := tries + 1.
		tries = 1 ifTrue: [ self class failWithAStrayIn: region ].
		self send: root of: region ]
			on: ZeroDivide
			do: [ :e |
				first := self send: root of: region.
				e retry ].
	self assert: { #BoundaryViolation. #accepted. 2 } equals: { first. second. tries }.
	region := OwnedRegion create.
	root := self rootIn: region.
	kept := [ self class failWithAStrayIn: region ] on: ZeroDivide do: [ :e | e return: e ].
	text := kept messageText.
	self assert: #accepted equals: (self send: root of: region).
	self assert: text equals: kept messageText
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAMessageThatIsSentAgain [
	"The handler of a MessageNotUnderstood hands the unit over and sends the message again. The message holds its argument,
	and so does the activation that sent it: a stray refuses the unit, and anything else arrives unchanged."
	#(#stray #other) with: #(#BoundaryViolation #accepted) do: [ :kind :expected |
		| region root var outcome size |
		region := OwnedRegion create.
		root := self rootIn: region.
		outcome := nil.
		size := [ ConformanceUnitKeeper new
			askElsewhereForTheSizeOf: (kind == #stray ifTrue: [ self class strayIn: region ] ifFalse: [ #(1 2 3) asArray ]) ]
				on: MessageNotUnderstood
				do: [ :e |
					outcome := self send: root of: region.
					e sendAgain ].
		self assert: { kind. expected } equals: { kind. outcome }.
		self assert: (kind == #stray ifTrue: [ 1 ] ifFalse: [ 3 ]) equals: size ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAGeneratorInUse [
	"It goes on where it was. What its blocks have captured is held, and its producer is another process."
	| var region var root numbers var stray doubled |
	region := OwnedRegion create.
	root := self rootIn: region.
	numbers := Generator on: [ :yielder | 1 to: 5 do: [ :i | yielder yield: i ] ].
	self assert: 1 equals: numbers next.
	stray := self class strayIn: region.
	doubled := self class over: numbers adding: stray.
	stray := nil.
	self assert: 3 equals: doubled next.
	self assert: #BoundaryViolation equals: (self send: root of: region).
	self assert: 4 equals: doubled next.
	region := OwnedRegion create.
	root := self rootIn: region.
	self class leaveAStrayIn: region.
	self assert: #accepted equals: (self send: root of: region).
	self assert: { 5. 6. true } equals: { doubled next. doubled next. doubled atEnd }
]

{ #category : #support }
ConformanceUnitHoldersTest class >> over: aGenerator adding: aStray [
	^ aGenerator collect: [ :each | each + aStray size ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAUnitThatSomebodyElseHadBefore [
	"An actor that has got its unit in a message holds members like any other owner. What its former owner may still hold
	is not asked for yet."
	| var region var root keeper |
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: (Array new: 1) ].
	keeper := self actor.
	(keeper request: #receive:besides: with: (TransferArgument root: root unit: (TransferUnit define: region)) with: nil) value.
	root := nil.
	region := nil.
	(keeper request: #spoil) value.
	self assert: #BoundaryViolation equals: (keeper request: #passOnTo: with: self actor) value.
	(keeper request: #hold: with: nil) value.
	self assert: #accepted equals: (keeper request: #passOnTo: with: self actor) value
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testWhileAChildRuns [
	"The child may hold what it has read in storage of its creator, which is not asked for yet. What the creator holds
	refuses the unit as it does after the child has settled."
	#(true false) do: [ :runs |
		| region root var stray outcomes |
		region := OwnedRegion create.
		root := self rootIn: region.
		stray := self class strayIn: region.
		outcomes := TaskScope run: [ :scope |
			| child first second |
			runs ifFalse: [ Checkpoint reach: #theUnitHasBeenSent ].
			child := scope fork: [ Checkpoint await: #theUnitHasBeenSent. #settled ].
			runs ifFalse: [ child value ].
			first := self send: root of: region.
			self assert: 1 equals: stray size.
			stray := nil.
			second := self send: root of: region.
			runs ifTrue: [ Checkpoint reach: #theUnitHasBeenSent ].
			{ first. second } ].
		self assert: #(#BoundaryViolation #accepted) asArray equals: outcomes ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> registerIn: another over: aRegion [
	"{ A range over an object of another that leads to a stray of aRegion. A subregion of another with such an object and with
	an empty Array. That Array. The object of the range. }"
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| leading empty first |
		leading := another allocateDuring: [ (1 to: 2) collect: [ :i | Array new: 1 ] ].
		leading do: [ :each | each at: 1 put: (self strayIn: aRegion) ].
		empty := another allocateDuring: [ Array new: 1 ].
		first := leading at: 1.
		{ another control registerRangeOf: first from: 1 length: 1.
		another control registerSubregionContaining: { leading at: 2. empty }.
		empty.
		first } ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testRegistrationsInAnotherRegionOfTheOwner [
	"§4.12.4: a descriptor holds nothing, but it answers what it covers. Nothing of that leads to a stray once the unit has
	gone. What is held refuses the unit, and the registrations stay."
	#(false true) do: [ :isHeld |
		| region another root made empty first |
		region := OwnedRegion create.
		another := OwnedRegion create.
		root := self rootIn: region.
		made := self class registerIn: another over: region.
		empty := made at: 3.
		first := isHeld ifTrue: [ made at: 4 ] ifFalse: [ nil ].
		made at: 4 put: nil.
		self
			assert: isHeld -> (isHeld ifTrue: [ #BoundaryViolation ] ifFalse: [ #accepted ])
			equals: isHeld -> (self send: root of: region).
		self assert: isHeld equals: (made at: 1) isValid.
		self assert: isHeld equals: (made at: 1) target notNil.
		self assert: isHeld equals: first notNil.
		self assert: (isHeld ifTrue: [ 2 ] ifFalse: [ 1 ]) equals: (made at: 2) parts size.
		self assert: ((made at: 2) parts anySatisfy: [ :each | each == empty ]) ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> strayIn: aRegion madeBy: aSymbol [
	"A stray whose place in the region is another than that of the objects allocated there one after the other, or that no
	longer has the region's own tag."
	| outside |
	outside := OrderedCollection new.
	aSymbol == #registration ifTrue: [
		| stray |
		stray := self strayIn: aRegion.
		aRegion control registerSubregionContaining: { stray }.
		^ stray ].
	aSymbol == #transaction ifTrue: [ ^ Transaction atomic: [ aRegion allocateDuring: [ Array with: outside ] ] ].
	^ self strayOfAChildWithALeaseInto: aRegion
]

{ #category : #support }
ConformanceUnitHoldersTest class >> strayOfAChildWithALeaseInto: aRegion [
	"The child borrows an Array of another region of this process, and may refer to it in what it allocates."
	| another lent plan |
	another := OwnedRegion create.
	lent := another allocateDuring: [ Array new: 1 ].
	plan := (BorrowRequest exclusive: (another registerRangeOf: lent from: 1 length: 1))
		, (AllocationRequest into: aRegion descriptor named: #growth).
	^ TaskScope run: [ :scope |
		| child |
		child := scope fork: [ :authority | (authority allocationNamed: #growth) allocateDuring: [ Array with: lent ] ] under: plan.
		scope join.
		child value ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAStrayFromAnotherPlace [
	"Registered as a part of the region, allocated by a transaction, or by a child under a lease."
	#(#registration #transaction #lease) do: [ :way |
		| region root stray |
		region := OwnedRegion create.
		root := self rootIn: region.
		stray := self class strayIn: region madeBy: way.
		self assert: way -> #BoundaryViolation equals: way -> (self send: root of: region).
		self assert: way -> 1 equals: way -> stray size ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testARootThatIsNoMember [
	"The region itself may go, but the root of the message is an object of this process's own, or a value that leads to
	one."
	{ Array with: #root. 1 -> (Array with: #root) } do: [ :root |
		| region outcome |
		region := OwnedRegion create.
		self rootIn: region.
		outcome := [ self actor send: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region)).
			#accepted ]
				on: BoundaryViolation
				do: [ :e | e return: #BoundaryViolation ].
		self assert: #BoundaryViolation equals: outcome ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> weakArrayWithAStrayBehindIn: aRegion [
	"A weak array of the current process. Its referent is an Array of the process that nothing else holds, and that holds
	a stray."
	^ RuntimeDiagnostics withoutLevelZeroDo: [ WeakArray with: (Array with: (self strayIn: aRegion)) ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAnObjectOfTheOwnerThatLeadsToAStray [
	"§4.12.4, decided allocations: nothing yields an allocation from which the stray can be reached."
	| region root weak |
	region := OwnedRegion create.
	root := self rootIn: region.
	weak := self class weakArrayWithAStrayBehindIn: region.
	self assert: #accepted equals: (self send: root of: region).
	self assert: (weak at: 1) isNil
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testARefusedTransferClearsNothing [
	"Of two strays a variable holds one, and a weak reference alone designates the other, if no collection comes between."
	| region root weak stray before had has |
	region := OwnedRegion create.
	root := self rootIn: region.
	weak := self class weakStrayIn: region.
	stray := self class strayIn: region.
	before := RuntimeDiagnostics collections at: 1.
	had := (weak at: 1) notNil.
	self assert: #BoundaryViolation equals: (self send: root of: region).
	has := (weak at: 1) notNil.
	(had and: [ (RuntimeDiagnostics collections at: 1) = before ]) ifTrue: [ self assert: has ].
	self assert: 1 equals: stray size
]

{ #category : #support }
ConformanceUnitHoldersTest >> whileOthersCollect: aBlock [
	"The value of aBlock. Beside it another process stops everybody again and again with a collection, which moves what a
	walk has seen."
	| collector done |
	done := SharedStorage size: 1 initial: false.
	collector := [ (1 to: 20) detect: [ :i |
		RuntimeDiagnostics collectGarbage.
		200 timesRepeat: [ Processor yield ].
		done at: 1 ] ifNone: [ nil ] ] future.
	^ [ aBlock value ] ensure: [
		done at: 1 put: true.
		collector value ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAUnitWithoutALimitInAMessage [
	"100,000 objects one behind the other."
	| region list |
	region := OwnedRegion create.
	list := region allocateDuring: [ self class listOf: 100000 ].
	self assert: #accepted equals: (self whileOthersCollect: [ self send: list of: region ])
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAUnitWithoutALimitAsTheResultOfAProcess [
	| receiver |
	receiver := TransferReceiver new.
	self assert: #root equals: (self whileOthersCollect: [
		[ TransferResult build: [ ConformanceUnitHoldersTest listOf: 100000 ] ] futureTransferTo: receiver.
		receiver claim at: 1 ])
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAUnitWithOneLargeObject [
	"300,000 slots."
	| region |
	region := OwnedRegion create.
	self assert: #accepted equals: (self whileOthersCollect: [
		self send: (region allocateDuring: [ Array new: 300000 withAll: #root ]) of: region ])
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testWhatALongWalkHasSeenBefore [
	"The walks go on in steps, and a collection between two of them moves what they have seen. Weak references and
	ephemerons designate objects that were seen early, in the unit and in the storage of this process, and they stay. A run
	that forces collections forces one after each step, and every second one puts the objects back where they were. So
	there are several pairs of lengths, for an even and an odd number of steps in each walk."
	#(6000 9000 12000 16000 21300) with: #(21300 6000 16000 9000 12000) do: [ :length :own |
		self assert: { length. own. true } equals: { length. own. self class sendAListOf: length holdingOneOf: own to: self actor } ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> sendAListOf: anInteger holdingOneOf: anotherInteger to: anActorReference [
	"Whether the references back are as they were made, in the unit that the actor has got and in the storage of this process."
	| region list mine |
	region := OwnedRegion create.
	list := region allocateDuring: [ self linkedWithReferencesBack: anInteger ].
	mine := self linkedWithReferencesBack: anotherInteger.
	anActorReference send: #receive: with: (TransferArgument root: list unit: (TransferUnit define: region)).
	^ ((self referencesBackOf: mine) allSatisfy: [ :each | each ])
		and: [ (anActorReference request: #referencesBack) value allSatisfy: [ :each | each ] ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> linkedWithReferencesBack: anInteger [
	"A list whose first node, { #root. the next one. nil. a weak array. an ephemeron }, designates the second node weakly and
	as a key, whose value is a further node. Nothing else refers to the second node, so the walk comes past it once."
	| second |
	second := Array with: #second with: ((1 to: anInteger) inject: nil into: [ :next :i | Array with: i with: next ]).
	^ { #root. second. nil. WeakArray with: second. Ephemeron key: second value: (Array with: #value) }
]

{ #category : #support }
ConformanceUnitHoldersTest class >> referencesBackOf: aList [
	"Whether the weak reference, the key and the value are as they were made."
	| ephemeron |
	ephemeron := aList at: 5.
	^ { ((aList at: 4) at: 1) == (aList at: 2).
		ephemeron key == (aList at: 2).
		ephemeron value notNil and: [ (ephemeron value at: 1) == #value ] } asReadOnlyCopy
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAnEphemeronBeforeAndAfterItsKey [
	"What an ephemeron keeps is held if its key is, whichever the walk comes past first, and where the key is itself what
	another ephemeron keeps. In the storage of this process, and in the unit."
	#(#(#key #ephemeron) #(#ephemeron #key)) do: [ :order |
		| region root key var next chain held |
		region := OwnedRegion create.
		root := self rootIn: region.
		key := Array new: 1.
		next := Array new: 1.
		chain := RuntimeDiagnostics withoutLevelZeroDo: [ {
			Ephemeron key: next value: (self class strayIn: region).
			Ephemeron key: key value: next } ].
		next := nil.
		held := order first == #key ifTrue: [ { key. chain } ] ifFalse: [ { chain. key } ].
		self assert: order -> #BoundaryViolation equals: order -> (self send: root of: region).
		self deny: ((chain at: 1) value isNil or: [ held isEmpty ]) ].
	#(#key #ephemeron) do: [ :near |
		| region root |
		region := OwnedRegion create.
		root := region allocateDuring: [ self class rootNear: near ].
		(root at: 4) value: (Array with: #outside).
		(root at: 4 put: nil) isNil ifFalse: [ self fail: 'the root holds the ephemeron by its other slots alone' ].
		self assert: near -> #BoundaryViolation equals: near -> (self send: root of: region) ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> rootNear: aSymbol [
	"{ #root. near. far. the ephemeron }: the key or the ephemeron itself, whichever aSymbol says, and the other one two
	Arrays further away. The caller takes the last slot away."
	| key ephemeron |
	key := Array new: 1.
	ephemeron := Ephemeron key: key value: nil.
	^ aSymbol == #key
		ifTrue: [ { #root. key. { { ephemeron } }. ephemeron } ]
		ifFalse: [ { #root. ephemeron. { { key } }. ephemeron } ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> listOf: anInteger [
	| var list |
	1 to: anInteger do: [ :i | list := Array with: #root with: list ].
	^ list
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheRefusalSaysWhoHoldsWhat [
	"A program that looks right is refused on account of an object that its root doesn't reach. So the text names it."
	| region root stray text |
	region := OwnedRegion create.
	root := self rootIn: region.
	stray := self class strayIn: region.
	text := [ self actor send: #receive: with: (TransferArgument root: root unit: (TransferUnit define: region)). '' ]
		on: BoundaryViolation
		do: [ :e | e return: e messageText ].
	self assert: (text includesSubstring: 'its root does not reach').
	self assert: (text includesSubstring: 'an instance of Array').
	self assert: 1 equals: stray size
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testNoTwoProcessesReachOneReferenceIntoAUnit [
	<conforms: 'F-34.3-282'>
	<conforms: 'F-34.3-283'>
	"Both rows ask what becomes of a transaction that has read a reference into a unit while another process publishes over
	the place. The place would have to be one that two processes reach at a time. Shared storage is, and takes no such
	reference, in a transaction either. Storage that is lent isn't: as long as the transaction of a borrower runs, the owner
	can't write there. So neither row can come about (docs/maintain/conformance.md)."
	| region member holder cell shared |
	region := OwnedRegion create.
	member := region allocateDuring: [ Array with: #member ].
	cell := SharedStorage size: 1 initial: nil.
	shared := SharedRegion create allocateDuring: [ Array new: 1 ].
	self should: [ Smalltalk at: #ConformanceTransferScratch put: member ] raise: BoundaryViolation.
	{ [ cell at: 1 put: member ]. [ shared at: 1 put: member ]. [ shared at: 1 put: 1 -> member ] } do: [ :store |
		self should: store raise: BoundaryViolation.
		self should: [ Transaction atomic: store ] raise: BoundaryViolation ].
	self assert: { nil. nil } equals: { cell at: 1. shared at: 1 }.
	holder := OwnedRegion create.
	#(#(#exclusive: #read282 #tried282) #(#readOnly: #read283 #tried283)) do: [ :row |
		| place |
		place := holder allocateDuring: [ Array with: member ].
		TaskScope run: [ :scope |
			| reader |
			reader := scope
				fork: [ Transaction atomic: [
					| seen |
					seen := place at: 1.
					Checkpoint reach: (row at: 2).
					Checkpoint await: (row at: 3).
					seen notNil and: [ (place at: 1) == seen ] ] ]
				under: (BorrowRequest perform: (row at: 1) with: holder control wholeRegionFootprint).
			Checkpoint await: (row at: 2).
			self should: [ place at: 1 put: nil ] raise: AccessSuspended.
			Checkpoint reach: (row at: 3).
			scope join.
			self assert: reader value ].
		place at: 1 put: nil ].
	self assert: #member equals: (member at: 1)
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest class >> planFrom: aRandom [
	"Twelve nodes, each { whether it lies in the unit. #plain, #weak or #ephemeron. the numbers of the two that it refers
	to }, 0 for none. Node 1 is the root. Few nodes of the unit refer to one outside it, or every transfer would be refused."
	| inUnit inside |
	inUnit := (1 to: 12) collect: [ :i | i = 1 or: [ (aRandom nextInt: 10) <= 6 ] ].
	inside := (1 to: 12) select: [ :i | inUnit at: i ].
	^ (1 to: 12) collect: [ :i |
		| kind pick |
		kind := i = 1
			ifTrue: [ #plain ]
			ifFalse: [ #(#plain #plain #plain #weak #ephemeron) at: (aRandom nextInt: 5) ].
		pick := [ :least |
			((inUnit at: i) and: [ (aRandom nextInt: 8) > 1 ])
				ifTrue: [ least = 0 & ((aRandom nextInt: 3) = 1)
					ifTrue: [ 0 ]
					ifFalse: [ inside at: (aRandom nextInt: inside size) ] ]
				ifFalse: [ (aRandom nextInt: 13 - least) - 1 + least ] ].
		{ inUnit at: i. kind. pick value: (kind == #plain ifTrue: [ 0 ] ifFalse: [ 1 ]). pick value: 0 } ]
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest class >> build: aPlan in: aRegion holding: numbers [
	"{ the root. the Array through which the current process holds the nodes with the given numbers }. A node is an Array
	with its number, for the root #root, the two nodes that a plain one refers to, and the weak array or the ephemeron of
	another one."
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| nodes |
		nodes := aPlan collectWithIndex: [ :row :i |
			| make |
			make := [ Array with: (i = 1 ifTrue: [ #root ] ifFalse: [ i ]) with: nil with: nil with: nil ].
			(row at: 1) ifTrue: [ aRegion allocateDuring: make ] ifFalse: make ].
		aPlan doWithIndex: [ :row :i |
			| node first second |
			node := nodes at: i.
			first := (row at: 3) = 0 ifTrue: [ nil ] ifFalse: [ nodes at: (row at: 3) ].
			second := (row at: 4) = 0 ifTrue: [ nil ] ifFalse: [ nodes at: (row at: 4) ].
			(row at: 2) == #plain ifTrue: [ node at: 2 put: first; at: 3 put: second ] ifFalse: [
				| make |
				make := (row at: 2) == #weak
					ifTrue: [ [ WeakArray with: first ] ]
					ifFalse: [ [ Ephemeron key: first value: second ] ].
				node at: 4 put: ((row at: 1) ifTrue: [ aRegion allocateDuring: make ] ifFalse: make) ] ].
		{ nodes at: 1. numbers collect: [ :i | nodes at: i ] } ]
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest class >> reachedIn: aPlan from: numbers [
	"The rule: whether each node is held, if the nodes with the given numbers are. A plain node holds what it refers to, a
	weak one nothing, and an ephemeron its value if its key is held."
	| held var grows |
	held := Array new: 12 withAll: false.
	numbers do: [ :i | held at: i put: true ].
	grows := true.
	[ grows ] whileTrue: [
		grows := false.
		aPlan doWithIndex: [ :row :i |
			(held at: i) ifTrue: [
				| to |
				to := (row at: 2) == #plain
					ifTrue: [ { row at: 3. row at: 4 } ]
					ifFalse: [ ((row at: 2) == #ephemeron and: [ held at: (row at: 3) ]) ifTrue: [ { row at: 4 } ] ifFalse: [ #() ] ].
				to do: [ :k | (k = 0 or: [ held at: k ]) ifFalse: [ held at: k put: true. grows := true ] ] ] ] ].
	^ held
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest class >> mayGo: aPlan held: held [
	"Whether no member refers to a node outside the unit. A weak reference, or the key of an ephemeron, counts if something
	else holds the node that it designates, and the value of an ephemeron if its key is held."
	^ (1 to: 12) allSatisfy: [ :i |
		| row outside |
		row := aPlan at: i.
		outside := [ :k | k ~= 0 and: [ ((aPlan at: k) at: 1) not ] ].
		((row at: 1) and: [ held at: i ]) not or: [
			(row at: 2) == #plain
				ifTrue: [ ((outside value: (row at: 3)) or: [ outside value: (row at: 4) ]) not ]
				ifFalse: [ (held at: (row at: 3)) not or: [
					((outside value: (row at: 3)) or: [ (row at: 2) == #ephemeron and: [ outside value: (row at: 4) ] ]) not ] ] ] ]
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest class >> mayCarry: aPlan [
	"Whether no node of the unit, held or not, refers to one outside it in any way."
	^ aPlan allSatisfy: [ :row |
		(row at: 1) not or: [
			((row at: 2) == #weak ifTrue: [ #(3) ] ifFalse: [ #(3 4) ])
				allSatisfy: [ :i | (row at: i) = 0 or: [ (aPlan at: (row at: i)) at: 1 ] ] ] ]
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest class >> does: number leadToALeftOutNodeIn: aPlan held: held [
	"Whether a node of the unit that nobody holds can be reached from the node, by any reference, past nodes that nobody
	holds."
	| pending seen |
	pending := OrderedCollection with: number.
	seen := Set new.
	[ pending isEmpty ] whileFalse: [
		| k |
		k := pending removeFirst.
		(k = 0 or: [ (seen includes: k) or: [ held at: k ] ]) ifFalse: [
			((aPlan at: k) at: 1) ifTrue: [ ^ true ].
			seen add: k.
			pending add: ((aPlan at: k) at: 3).
			((aPlan at: k) at: 2) == #weak ifFalse: [ pending add: ((aPlan at: k) at: 4) ] ] ].
	^ false
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest class >> statesFrom: nodes [
	"Of each weak node and each ephemeron that strong references lead to from the given ones: twice its number, and one more
	if it has been cleared. A node that belongs to somebody else isn't looked into."
	| pending seen states |
	pending := OrderedCollection withAll: nodes.
	seen := Set new.
	states := OrderedCollection new.
	[ pending isEmpty ] whileFalse: [
		| node number |
		node := pending removeFirst.
		number := node isNil ifTrue: [ nil ] ifFalse: [ [ node at: 1 ] on: OwnershipError do: [ :e | e return: nil ] ].
		(number isNil or: [ seen includes: number ]) ifFalse: [
			| special |
			seen add: number.
			pending add: (node at: 2); add: (node at: 3).
			special := node at: 4.
			special isNil ifFalse: [
				| cleared |
				cleared := (special isKindOf: Ephemeron)
					ifTrue: [ pending add: special value. special key isNil ]
					ifFalse: [ (special at: 1) isNil ].
				states add: number * 2 + (cleared ifTrue: [ 1 ] ifFalse: [ 0 ]) ] ] ].
	^ states asArray asReadOnlyCopy
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest >> check: answers of: aPlan held: held seed: seed [
	"Answers are the states, as statesFrom: answers them, in the storage of this process and then in the unit. What
	designates a held node has not been cleared. Of a node that nobody holds the transfer has the choice only if every node
	of the unit may go, held or not: then it may take all of them along and clear nothing (§4.17.4, Carried). Otherwise
	everything in the unit that designates such a node has been cleared, and in the storage of this process what
	designates one that was left out or that leads to one."
	| carries cleared |
	carries := self class mayCarry: aPlan.
	cleared := Set new.
	answers do: [ :states |
		states do: [ :state |
			| number row referent |
			number := state // 2.
			row := aPlan at: number.
			referent := row at: 3.
			(held at: referent)
				ifTrue: [ self assert: state even description: 'seed ' , seed printString , ': cleared, node ' , number printString ]
				ifFalse: [
					carries
						ifTrue: [
							"A collection may have come since the first answer, but what has been cleared stays so."
							state odd
								ifTrue: [ cleared add: referent ]
								ifFalse: [ self deny: (cleared includes: referent) description: 'seed ' , seed printString , ': back again, node ' , referent printString ] ]
						ifFalse: [
							((row at: 1) or: [ (self class does: referent leadToALeftOutNodeIn: aPlan held: held)
								or: [ (row at: 2) == #ephemeron and: [ self class does: (row at: 4) leadToALeftOutNodeIn: aPlan held: held ] ] ])
									ifTrue: [ self deny: state even description: 'seed ' , seed printString , ': kept, node ' , number printString ] ] ] ] ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testRandomGraphsGoByTheRule [
	<conforms: 'F-34.3-271'>
	<conforms: 'F-34.3-285'>
	self sendTheGraphsFrom: 1 to: 200
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testMoreRandomGraphsGoByTheRule [
	"In a test of its own, since a run that forces many collections takes long for each graph."
	<conforms: 'F-34.3-271'>
	<conforms: 'F-34.3-285'>
	self sendTheGraphsFrom: 201 to: 400
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest >> sendTheGraphsFrom: first to: last [
	"Both outcomes come up often."
	| accepted |
	accepted := (first to: last) inject: 0 into: [ :sum :seed | sum + (self sendTheGraphOf: seed) ].
	self assert: (accepted between: 50 and: 150) description: accepted printString
]

{ #category : #'random graphs' }
ConformanceUnitHoldersTest >> sendTheGraphOf: seed [
	"1 if the unit could go."
	| random plan numbers held mayGo region built actor outcome |
	random := Random seed: seed.
	plan := self class planFrom: random.
	numbers := (1 to: 12) select: [ :i | (random nextInt: 5) = 1 ].
	held := self class reachedIn: plan from: numbers , #(1).
	mayGo := self class mayGo: plan held: held.
	region := OwnedRegion create.
	built := self class build: plan in: region holding: numbers.
	actor := self actor.
	outcome := [ actor send: #receive: with: (TransferArgument root: (built at: 1) unit: (TransferUnit define: region)).
		#accepted ]
			on: BoundaryViolation
			do: [ :e | e return: #BoundaryViolation ].
	self assert: seed -> (mayGo ifTrue: [ #accepted ] ifFalse: [ #BoundaryViolation ]) equals: seed -> outcome.
	mayGo ifFalse: [ ^ 0 ].
	self
		check: { self class statesFrom: (built at: 2). (actor request: #statesOfWeakReferences) value }
		of: plan
		held: held
		seed: seed.
	^ 1
]

{ #category : #support }
ConformanceUnitHoldersTest class >> rootIn: aRegion withEphemeronKey: anObject [
	"The value is storage of the current process."
	| own |
	own := Array with: #own.
	^ aRegion allocateDuring: [ Array with: #root with: (Ephemeron key: anObject value: own) ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testTheReferenceOfAnActorAtWork [
	"§4.12.4: a turn can ask for its actor, and a message that waits holds its target. So the reference is held, though no
	variable has it. Once the actor is idle and nobody has its reference, the ephemeron is cleared."
	| region root |
	self assert: #BoundaryViolation equals: (self actor request: #sendWithMyselfAsKeyTo: with: self actor) value.
	region := OwnedRegion create.
	root := self class rootIn: region withEphemeronKeyOfABusyActorUntil: #goOnWithTheTarget.
	self assert: #BoundaryViolation equals: (self send: root of: region).
	Checkpoint reach: #goOnWithTheTarget.
	"Its turn may not have begun yet, and what has been reached is forgotten when the test ends: the actor would wait for ever."
	Checkpoint await: #theTargetWentOn
]

{ #category : #support }
ConformanceUnitHoldersTest class >> rootIn: aRegion withEphemeronKeyOfABusyActorUntil: aSymbol [
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| busy |
		busy := (Actor spawn: ConformanceUnitKeeper with: (ActorSpec named: 'unitKeeper')) reference.
		busy send: #waitFor:thenReach: with: aSymbol with: #theTargetWentOn.
		busy send: #letGo.
		self rootIn: aRegion withEphemeronKey: busy ]
]

{ #category : #support }
ConformanceUnitHoldersTest class >> designate: aSymbol in: aRegion [
	"{ The root of aRegion, whose weak slot or ephemeron yields something of the current process that may not go along. A weak
	array of the process for the same. One for an object that leads to it, a shared one if it can be. An ended activation with
	a variable for it. }"
	^ RuntimeDiagnostics withoutLevelZeroDo: [
		| thing before root |
		thing := aSymbol == #ownObject
			ifTrue: [ Array with: #own ]
			ifFalse: [ aSymbol == #copy
				ifTrue: [ { Array with: #own } asReadOnlyCopy ]
				ifFalse: [ aSymbol == #readOnlyKey
					ifTrue: [ { #a. #key } asReadOnlyCopy ]
					ifFalse: [ SharedRegion create allocateDuring: [ Array with: #key ] ] ] ].
		before := (#(#readOnlyKey #sharedKey #keyBehindAnother) includes: aSymbol)
			ifTrue: [ SharedRegion create allocateDuring: [ Array with: thing ] ]
			ifFalse: [ Array with: thing ].
		root := (#(#readOnlyKey #sharedKey #keyBehindAnother) includes: aSymbol)
			ifTrue: [ self rootIn: aRegion withEphemeronKey: thing ]
			ifFalse: [ aRegion allocateDuring: [ Array with: #root with: (WeakArray with: thing) ] ].
		aSymbol == #keyBehindAnother
			ifTrue: [ { root. WeakArray new: 1. WeakArray with: before. self endedActivationWith: before } ]
			ifFalse: [ { root. WeakArray with: thing. WeakArray with: before. self endedActivationWith: thing } ] ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testNothingYieldsWhatWasCleared [
	"§28.4, 'Clearing is final': the unit goes, since nobody holds what its weak reference designates, and that is cleared.
	So the weak references of this process to the same object, and to one from which it can be reached, are cleared too, and
	the variable of an activation that has ended."
	#(#ownObject #copy #readOnlyKey #sharedKey #keyBehindAnother) do: [ :way |
		| region made |
		region := OwnedRegion create.
		made := self class designate: way in: region.
		self assert: { way. #accepted } equals: { way. self send: (made at: 1) of: region }.
		self assert: { way. nil. nil. nil } equals: { way. (made at: 2) at: 1. (made at: 3) at: 1. (made at: 4) tempAt: 1 } ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAnObjectOfAnotherRegionThatHadAnotherOwner [
	"The weak reference of the unit designates an object of another region of this process. An actor had that region
	before and has kept the object, which the storage of this process doesn't tell."
	| keeper receiver var second first root |
	keeper := self actor.
	receiver := TransferReceiver new.
	keeper request: #resultThatIKeep withArguments: #() transferTo: receiver.
	second := receiver claim.
	first := OwnedRegion create.
	root := self class rootIn: first designating: second.
	second := nil.
	self assert: #BoundaryViolation equals: (self send: root of: first).
	self deny: ((root at: 2) at: 1) isNil.
	(keeper request: #letGo) value.
	self assert: #accepted equals: (self send: root of: first)
]

{ #category : #support }
ConformanceUnitHoldersTest class >> rootIn: aRegion designating: anObject [
	^ aRegion allocateDuring: [ Array with: #root with: (WeakArray with: anObject) ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testAnObjectOfAnotherRegionThatLeadsIntoTheUnit [
	"An actor has kept an object of another region of this process, and that object alone has the reference to a stray of the
	unit. So the actor holds the stray."
	| keeper receiver first root |
	keeper := self actor.
	receiver := TransferReceiver new.
	keeper request: #resultThatIKeep withArguments: #() transferTo: receiver.
	first := OwnedRegion create.
	root := self rootIn: first.
	self class refer: receiver claim toAStrayIn: first.
	self assert: #BoundaryViolation equals: (self send: root of: first).
	(keeper request: #letGo) value.
	self assert: #accepted equals: (self send: root of: first)
]

{ #category : #support }
ConformanceUnitHoldersTest class >> refer: anArray toAStrayIn: aRegion [
	anArray at: 1 put: (self strayIn: aRegion)
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testWhatAnEarlierOwnerReachesWithoutHoldingIt [
	"An actor answers with a unit and keeps something that leads to a member and holds nothing, a weak reference to an object
	of its own, say. Later the actor takes that object and holds it, and with it the member, which alone has the reference
	to a stray of another unit of this process. So that unit can't go, and it can once the actor has let go."
	ConformanceUnitKeeper waysToAMember do: [ :way |
		| keeper receiver first root outcome |
		keeper := self actor.
		receiver := TransferReceiver new.
		keeper request: #resultWhoseMemberIReachBy: withArguments: { way key } transferTo: receiver.
		first := OwnedRegion create.
		root := self rootIn: first.
		self class referTheFirstOf: receiver claim toAStrayIn: first.
		outcome := (keeper request: #holdWhatIReachBy: with: way key) value
			ifTrue: [ #BoundaryViolation ]
			ifFalse: [ #accepted ].
		self assert: { way key. outcome } equals: { way key. self send: root of: first }.
		outcome == #accepted ifFalse: [
			(keeper request: #letGo) value.
			self assert: { way key. #accepted } equals: { way key. self send: root of: first } ] ]
]

{ #category : #tests }
ConformanceUnitHoldersTest >> testWhatAnEarlierOwnerReachesIsNoLongerTheirs [
	"§4.17.2: the actor of the test before gets nothing out of the member that it reaches, and can't change it."
	| keeper receiver root |
	keeper := self actor.
	receiver := TransferReceiver new.
	keeper request: #resultWhoseMemberIReachBy: withArguments: #(#object) transferTo: receiver.
	root := receiver claim.
	(root at: 1) at: 1 put: #secret.
	(keeper request: #holdWhatIReachBy: with: #object) value ifTrue: [
		| attempts |
		attempts := (keeper request: #attemptsOnTheMember) value.
		self assert: 22 equals: attempts size.
		self assert: #() asArray equals: (attempts reject: [ :each | #(#OwnershipError #BoundaryViolation) includes: each ]) ].
	self assert: #secret equals: ((root at: 1) at: 1)
]

{ #category : #support }
ConformanceUnitHoldersTest class >> referTheFirstOf: anArray toAStrayIn: aRegion [
	self refer: (anArray at: 1) toAStrayIn: aRegion.
	anArray at: 1 put: nil
]
