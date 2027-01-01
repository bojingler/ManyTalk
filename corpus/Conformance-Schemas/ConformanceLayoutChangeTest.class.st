"Conformance tests of the change of an identity class's instance variables while instances exist (spec
§28.3, 'Layout modification of identity classes'; rows F-34.3-591 to F-34.3-596 and
F-34.3-248). Each test defines a class of its own name in this package, makes instances of it where the
row wants them, changes the class with Behavior primReshape: and removes it. The class has an
instance variable alpha and, behind it, whatever the test adds; it counts in made how often its
initialize has run, so that a test sees whether a change ran code of an instance."
Class {
	#name : #ConformanceLayoutChangeTest,
	#superclass : #TestCase,
	#category : 'Conformance-Schemas'
}

{ #category : #fixtures }
ConformanceLayoutChangeTest class >> define: aName type: aType superclass: aSuperclassName [
	"A class of the instance variables alpha and made, with their accessors."
	PackageManager apply: (ClassSave
		package: #'Conformance-Schemas'
		definition: 'Class {
	#name : #' , aName , ',
	#superclass : #' , aSuperclassName , ',
	#type : #' , aType , ',
	#instVars : [ ''alpha'', ''made'' ],
	#category : ''Conformance-Schemas''
}'
		comment: 'A class whose layout a test changes (ConformanceLayoutChangeTest)'
		newVersion: false
		methods: {
			{ #instance. 'initialize
	made := (made ifNil: [ 0 ]) + 1'. 'initialization' }.
			{ #instance. 'made
	^ made'. 'accessing' }.
			{ #instance. 'alpha
	^ alpha'. 'accessing' }.
			{ #instance. 'alpha: anObject
	alpha := anObject'. 'accessing' } }).
	^ Smalltalk at: aName asSymbol
]

{ #category : #fixtures }
ConformanceLayoutChangeTest class >> add: aVariable to: aClass [
	"Add the instance variable and its accessors. Answers what the change says of each class."
	| epoch answer |
	epoch := RuntimeDiagnostics layoutEpoch.
	answer := Behavior primReshape: {
		#classes -> { { aClass. (aClass instanceVariableNames copyWith: aVariable) } }.
		#layoutEpoch -> epoch }.
	PackageManager apply: (MethodSave behavior: aClass source: aVariable , '
	^ ' , aVariable category: 'accessing').
	PackageManager apply: (MethodSave behavior: aClass source: aVariable , ': anObject
	' , aVariable , ' := anObject' category: 'accessing').
	^ answer
]

{ #category : #fixtures }
ConformanceLayoutChangeTest class >> remove: aVariable from: aClass methods: sources [
	"Remove the instance variable and the accessors that add:to: made, with the methods sources in place
	of those that used it. Answers what the change says of each class."
	| epoch |
	(Array with: aVariable asSymbol with: (aVariable , ':') asSymbol) do: [ :each |
		PackageManager apply: (MethodRemoval behavior: aClass selector: each) ].
	epoch := RuntimeDiagnostics layoutEpoch.
	^ Behavior primReshape: {
		#classes -> { { aClass. aClass instanceVariableNames reject: [ :each | each asString = aVariable ] } }.
		#methods -> (sources collect: [ :each | { aClass. MethodCompiler modelFor: each in: aClass. each. #accessing } ]) asArray.
		#layoutEpoch -> epoch }
]

{ #category : #fixtures }
ConformanceLayoutChangeTest class >> refusalOf: aBlock [
	"The name of the class of the Error that aBlock signals, or #ok."
	^ [ aBlock value. #ok ] on: Error do: [ :e | e return: e class name asSymbol ]
]

{ #category : #fixtures }
ConformanceLayoutChangeTest >> with: aType do: aBlock [
	"Evaluate aBlock with a class of its own, which goes afterwards."
	| name |
	name := 'ConformanceLayout' , (Array new: 1) identityHash printString.
	^ [ aBlock value: (self class define: name type: aType superclass: 'IdentityObject') ]
		ensure: [ PackageManager apply: (ClassRemoval className: name asSymbol) ifRefused: [ :answer | answer ] ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testAnAddedVariableReachesEveryInstance [
	<conforms: 'F-34.3-591'>
	"§28.3: 'From that event every instance of the class and of its subclasses has the new layout,
	wherever it lies': in a region of a process, in an actor's and in a shared one. An added field
	is there and holds nil; what the others held, the identity and the identity hash stay; no
	initializer and no other method of an instance ran on account of it."
	self with: #normal do: [ :class |
		| own mine shared actor references hash sharedHash counts |
		own := OwnedRegion create.
		mine := own allocateDuring: [ class new alpha: #mine; yourself ].
		shared := SharedRegion create allocateDuring: [ class new alpha: #shared; yourself ].
		actor := Actor spawn: class.
		(actor reference request: #alpha: with: #actors) value.
		references := IdentityDictionary new.
		references at: mine put: #found.
		hash := mine identityHash.
		sharedHash := shared identityHash.
		counts := self class add: 'beta' to: class.
		self assert: class == ((counts at: 1) at: 1).
		self assert: 3 equals: ((counts at: 1) at: 2).
		self assert: #('alpha' 'made' 'beta') asArray equals: (class instanceVariableNames collect: [ :each | each asString ]).
		self assert: nil equals: (mine perform: #beta).
		self assert: nil equals: (shared perform: #beta).
		self assert: nil equals: (actor reference request: #beta) value.
		self assert: #mine equals: mine alpha.
		self assert: #shared equals: shared alpha.
		self assert: #actors equals: (actor reference request: #alpha) value.
		self assert: 1 equals: mine made.
		self assert: 1 equals: shared made.
		self assert: 1 equals: (actor reference request: #made) value.
		self assert: class == mine class.
		self assert: #found equals: (references at: mine).
		self assert: hash equals: mine identityHash.
		self assert: sharedHash equals: shared identityHash.
		"Each domain fills the field of its own instances."
		mine perform: #beta: with: 1.
		shared perform: #beta: with: 2.
		(actor reference request: #beta: with: 3) value.
		self assert: 1 equals: (mine perform: #beta).
		self assert: 2 equals: (shared perform: #beta).
		self assert: 3 equals: (actor reference request: #beta) value.
		self assert: nil equals: (class new perform: #beta).
		actor close ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testALoanAndARegisteredRangeStay [
	<conforms: 'F-34.3-592'>
	"§28.3: 'The modification is no conflicting layout modification in the sense of §4.13.4 … The
	grant is unchanged. An added field is storage of its object, and whoever may access the object
	under the grant may access the field'. One instance is lent exclusively to a child, a range of
	another's indexed slots is registered. The owner's access signals AccessSuspended as before
	until the loan has returned."
	self with: #variable do: [ :class |
		| region lent ranged part range log script |
		region := OwnedRegion create.
		lent := region allocateDuring: [ (class basicNew: 2) alpha: #lent; yourself ].
		ranged := region allocateDuring: [ (class basicNew: 3) alpha: #ranged; basicAt: 1 put: #one; basicAt: 2 put: #two; basicAt: 3 put: #three; yourself ].
		part := region registerSubregionContaining: (Array with: lent).
		range := region registerRangeOf: ranged from: 2 length: 2.
		log := SharedStorage size: 4 initial: nil.
		script := ScheduleScript named: #layoutChangeUnderALoan.
		script checkpoint: #lent592.
		script checkpoint: #changes592.
		script checkpoint: #changed592.
		script checkpoint: #goesOn592.
		script order: #lent592 before: #changes592.
		script order: #changed592 before: #goesOn592.
		self runSchedule: script during: [
			TaskScope run: [ :scope |
				scope
					fork: [
						lent alpha: #borrowed.
						Checkpoint reach: #lent592.
						Checkpoint reach: #goesOn592.
						log at: 1 put: (lent perform: #beta).
						lent perform: #beta: with: #written.
						log at: 2 put: (lent perform: #beta).
						log at: 3 put: lent alpha ]
					under: (BorrowRequest exclusive: part).
				Checkpoint reach: #changes592.
				self should: [ lent alpha ] raise: AccessSuspended.
				self class add: 'beta' to: class.
				self should: [ lent alpha ] raise: AccessSuspended.
				self should: [ lent perform: #beta ] raise: AccessSuspended.
				Checkpoint reach: #changed592.
				scope join ] ].
		self assert: #(nil #written #borrowed) asArray equals: ((1 to: 3) collect: [ :index | log at: index ]) asArray.
		self assert: #written equals: (lent perform: #beta).
		"The range names the slots that it named: lent now, it covers the second and the third."
		self assert: #(#one #two #three) asArray equals: ((1 to: 3) collect: [ :index | ranged basicAt: index ]) asArray.
		self assert: 3 equals: ranged basicSize.
		TaskScope run: [ :scope |
			scope
				fork: [
					ranged basicAt: 2 put: #second.
					ranged basicAt: 3 put: #third.
					log at: 4 put: (ConformanceLayoutChangeTest refusalOf: [ ranged basicAt: 1 put: #first ]) ]
				under: (BorrowRequest exclusive: range).
			scope join ].
		self assert: #OwnershipError equals: (log at: 4).
		self assert: #(#one #second #third) asArray equals: ((1 to: 3) collect: [ :index | ranged basicAt: index ]) asArray ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testWhoeverWaitsForAVariableKeepsItsPlace [
	"§28.3, §4.14.2 'Waiting order': six processes wait to write one variable of a lent object, in turn by a method and by reflection. After the third the
	class gets a variable in front of it, so that it has another number. The sixth still writes last, in each of ten rounds: in any other order, that
	would happen once in six times."
	self with: #normal do: [ :class |
		| region object |
		region := SharedRegion create.
		object := region allocateDuring: [ class new ].
		1 to: 10 do: [ :round |
			| returns writers |
			returns := SharedStorage size: 2 initial: false.
			writers := TaskScope run: [ :scope |
				| started |
				scope
					fork: [ returns at: 2 put: true. [ returns at: 1 ] whileFalse: [ Processor yield ] ]
					under: (BorrowRequest readOnly: region control wholeRegionFootprint).
				self waitUntil: [ returns at: 2 ].
				started := (1 to: 6) asArray collect: [ :number |
					| name writer |
					number = 4 ifTrue: [
						Behavior primReshape: {
							#classes -> { { class. (Array with: 'before' , round printString) , class instanceVariableNames } }.
							#layoutEpoch -> RuntimeDiagnostics layoutEpoch } ].
					name := 'writer' , number printString.
					writer := Task execute: [
						Processor activeProcess name: name.
						SharedRegion awaitAccessDuring: [
							number odd
								ifTrue: [ object alpha: round * 10 + number ]
								ifFalse: [ object instVarNamed: 'alpha' put: round * 10 + number ] ] ].
					self waitUntil: [ RuntimeDiagnostics processes anySatisfy: [ :row |
						(row at: 2) = name and: [ (row at: 4) == #waiting and: [ (row at: 5) == #access ] ] ] ].
					writer ].
				returns at: 1 put: true.
				scope join.
				started ].
			writers do: [ :each | each observation value ].
			self assert: round * 10 + 6 equals: object alpha ] ]
]

{ #category : #fixtures }
ConformanceLayoutChangeTest >> waitUntil: aBlock [
	"Yield until aBlock answers true; other processes make progress meanwhile."
	1 to: 2000000 do: [ :i |
		aBlock value ifTrue: [ ^ self ].
		Processor yield ].
	self fail: 'the awaited condition never held'
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testMembersOfASealedUnitAndOfOneInEscrow [
	<conforms: 'F-34.3-593'>
	"§28.3: sealing 'freezes no field', and a member of a unit in escrow is 'reshaped at the event,
	although no execution may access the unit. The claimant finds the layout that is current at the
	claim'. One unit is in escrow while the class changes, the other is sealed by a task that
	transfers it afterwards."
	self with: #normal do: [ :class |
		| inEscrow sealed script first second |
		inEscrow := TransferReceiver new.
		sealed := TransferReceiver new.
		(Task execute: [ TransferResult build: [ class new alpha: #escrow; yourself ] ] transferTo: inEscrow) observation value.
		self assert: #ready equals: inEscrow state.
		script := ScheduleScript named: #layoutChangeUnderASeal.
		script checkpoint: #sealed593.
		script checkpoint: #changes593.
		script checkpoint: #changed593.
		script checkpoint: #goesOn593.
		script order: #sealed593 before: #changes593.
		script order: #changed593 before: #goesOn593.
		self runSchedule: script during: [
			| producer |
			producer := Task
				execute: [
					| result |
					result := TransferResult build: [ class new alpha: #sealed; yourself ].
					Checkpoint reach: #sealed593.
					Checkpoint reach: #goesOn593.
					result ]
				transferTo: sealed.
			Checkpoint reach: #changes593.
			self class add: 'beta' to: class.
			Checkpoint reach: #changed593.
			producer observation value ].
		first := inEscrow claim.
		second := sealed claim.
		self assert: #(#escrow #sealed) asArray equals: { first alpha. second alpha }.
		self assert: nil equals: (first perform: #beta).
		self assert: nil equals: (second perform: #beta).
		first perform: #beta: with: 1.
		second perform: #beta: with: 2.
		self assert: { 1. 2 } equals: { first perform: #beta. second perform: #beta } ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testARemovedVariableTakesItsReferenceAway [
	<conforms: 'F-34.3-594'>
	"§28.3, 'Transfer validation': an acceptance examines an instance with the layout that is current at
	the acceptance, and a modification before it 'can make a transfer acceptable that would have been
	rejected, by removing the field that held an inadmissible reference'. A member of a sealed unit
	holds in beta an object of the sender, which an actor may not receive. What only the variable
	reached is unreachable from the event on (§4.12.4)."
	self with: #normal do: [ :class |
		| region member unit envelope actor held |
		self class add: 'beta' to: class.
		region := OwnedRegion create.
		member := region allocateDuring: [ class new alpha: #moves; yourself ].
		held := WeakArray new: 1.
		held at: 1 put: (OrderedCollection with: #private).
		member perform: #beta: with: (held at: 1).
		unit := TransferUnit define: region.
		envelope := TransferArgument root: member unit: unit.
		actor := Actor spawn: class.
		self should: [ (actor reference request: #alpha: with: envelope) value ] raise: BoundaryViolation.
		self assert: unit isSealed.
		self class remove: 'beta' from: class methods: #().
		self assert: #moves equals: member alpha.
		(actor reference request: #alpha: with: envelope) value.
		self should: [ member alpha ] raise: OwnershipError.
		RuntimeDiagnostics collectGarbage.
		self assert: nil equals: (held at: 1).
		actor close ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testAnActivationLosesTheRemovedFieldAlone [
	<conforms: 'F-34.3-595'>
	"§28.3, 'Activations entered before the event': a method that the modification replaces 'remains the
	code of the activations that were entered with it ... An access to a retained field proceeds. An
	access to a removed field signals FieldRemoved in the activation, before effect'. The activation
	has read beta, which lies before gamma, and a block of it has read it too. Whoever sends the message
	afterwards runs the new method."
	self with: #normal do: [ :class |
		| instance script var task source |
		self class add: 'beta' to: class.
		self class add: 'gamma' to: class.
		source := 'use: aBlock
	| log read try |
	log := OrderedCollection new.
	try := [ :block | block on: FieldRemoved do: [ :e | e return: #removed ] ].
	read := [ beta ].
	log add: beta; add: read value; add: gamma.
	aBlock value.
	log add: (try value: [ beta ]); add: (try value: read); add: (try value: [ beta := gamma := #lost ]).
	log add: gamma; add: alpha.
	gamma := #stored.
	log add: gamma; add: (alpha := alpha + 1).
	^ log asArray'.
		PackageManager apply: (MethodSave behavior: class source: source category: 'accessing').
		instance := class new alpha: 1; yourself.
		instance perform: #beta: with: 2.
		instance perform: #gamma: with: 3.
		script := ScheduleScript named: #layoutChangeUnderAnActivation.
		script checkpoint: #read595.
		script checkpoint: #changes595.
		script checkpoint: #changed595.
		script checkpoint: #goesOn595.
		script order: #read595 before: #changes595.
		script order: #changed595 before: #goesOn595.
		self runSchedule: script during: [
			task := Task execute: [
				| own |
				own := class new alpha: 1; yourself.
				own perform: #beta: with: 2.
				own perform: #gamma: with: 3.
				(own perform: #use: with: [ Checkpoint reach: #read595. Checkpoint reach: #goesOn595 ]) printString ].
			Checkpoint reach: #changes595.
			self class remove: 'beta' from: class methods: #('use: aBlock
	^ #replaced').
			Checkpoint reach: #changed595.
			"The store into gamma beside the refused one into beta had happened before it."
			self assert: '#(2 2 3 #removed #removed #removed #lost 1 #stored 2)' equals: task observation value ].
		self assert: #replaced equals: (instance perform: #use: with: nil).
		self assert: 3 equals: (instance perform: #gamma).
		self assert: 1 equals: instance alpha ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testAnAttemptThatWroteAFieldRunsAgain [
	<conforms: 'F-34.3-248'>
	"§28.3, 'Transactions': an attempt that has written a named field of an instance depends on the
	layout and is discarded, 'and its next attempt runs against the new layout'. The attempt wrote
	fields of its process's own object, indexed slots behind them, and a field of a shared one;
	what it wrote is gone before the next attempt begins. The change is one event and saves no method: a
	method saved afterwards is a change of code too, and would discard the second attempt."
	self with: #variable do: [ :class |
		| shared script var task |
		shared := SharedRegion create allocateDuring: [ class new alpha: 1; yourself ].
		script := ScheduleScript named: #layoutChangeUnderAnAttempt.
		script checkpoint: #wrote248.
		script checkpoint: #changes248.
		script checkpoint: #changed248.
		script checkpoint: #goesOn248.
		script order: #wrote248 before: #changes248.
		script order: #changed248 before: #goesOn248.
		self runSchedule: script during: [
			task := Task execute: [ ConformanceLayoutChangeTest changeUnderAnAttempt: class shared: shared ].
			Checkpoint reach: #changes248.
			self class grow: class by: 'beta'.
			Checkpoint reach: #changed248.
			self assert: '#tentative #tentative #tentative' equals: task observation value ].
		self
			assert: #('found248 1 #a #b, 2 variables, the last nil' 'found248 1 #a #b, 3 variables, the last nil') asArray
			equals: ((RuntimeDiagnostics checkpointTrace collect: [ :each | each asString ]) select: [ :each | each beginsWith: 'found248' ]) asArray.
		self assert: 2 equals: shared alpha ]
]

{ #category : #fixtures }
ConformanceLayoutChangeTest class >> changeUnderAnAttempt: aClass shared: anObject [
	"F-34.3-248's task. Each attempt notes what it finds in an object of the task's own — an arrival
	at a checkpoint stays when the attempt is discarded — and writes over it. Answers what the
	object holds at the end."
	| own describe |
	own := aClass basicNew: 2.
	own alpha: 1; basicAt: 1 put: #a; basicAt: 2 put: #b.
	describe := [ own alpha printString , ' ' , (own basicAt: 1) printString , ' ' , (own basicAt: 2) printString ].
	Transaction atomic: [
		Checkpoint reach: ('found248 ' , describe value , ', ' , aClass instSize printString , ' variables, the last ' , (own instVarAt: aClass instSize) printString) asSymbol.
		own alpha: #tentative; basicAt: 1 put: #tentative; basicAt: 2 put: #tentative.
		anObject alpha: anObject alpha + 1.
		Checkpoint reach: #wrote248.
		Checkpoint reach: #goesOn248 ].
	^ describe value
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testWhatIsNoLayoutChangeIsRefused [
	<conforms: 'F-34.3-596'>
	"§28.3's table: whether the instances are indexed 'need not be supported. An implementation that
	does not support it rejects it before effect'; and a class of protected runtime objects, of blocks
	or of contexts is 'rejected before effect'. So is a value class, and every class of the kernel's
	packages, which is stricter than the table."
	self with: #normal do: [ :class |
		| instance names epoch |
		instance := class new alpha: 1; yourself.
		names := class instanceVariableNames.
		epoch := RuntimeDiagnostics layoutEpoch.
		self assert: (PackageManager
			apply: (ClassUpdate
				className: class name asSymbol
				definition: 'Class { #name : #' , class name asString , ', #superclass : #IdentityObject, #type : #bytes, #category : ''Conformance-Schemas'' }'
				comment: nil)
			ifRefused: [ :answer | answer ]) isRefusal.
		{ Future. Process. BlockClosure. Task. OwnedRegion. SharedStorage. Behavior. Class. OrderedCollection. Object. String } do: [ :each |
			self
				assert: #InvalidDeclaration
				equals: (self class refusalOf: [
					Behavior primReshape: {
						#classes -> { { each. each instanceVariableNames copyWith: 'zeta' } }.
						#layoutEpoch -> epoch } ]) ].
		self assert: epoch equals: RuntimeDiagnostics layoutEpoch.
		self assert: names equals: class instanceVariableNames.
		self assert: 1 equals: instance alpha.
		self deny: (OrderedCollection instanceVariableNames anySatisfy: [ :each | each asString = 'zeta' ]) ]
]

{ #category : #'tests - beside others' }
ConformanceLayoutChangeTest >> testChangesBesideBusyProcesses [
	"One change after the other while other processes make, read and copy instances, write them inside
	transactions that run into each other, and lend them to a parallel collection. Each of them checks
	what it reads at every step and notes the first thing that is not what it wrote. Each change waits
	until each of them has come round again."
	self with: #variable do: [ :class |
		| stop wrong rounds shared busy added |
		stop := SharedStorage size: 1 initial: false.
		wrong := SharedStorage size: 1 initial: nil.
		rounds := SharedStorage size: 5 initial: 0.
		shared := SharedRegion create allocateDuring: [ (class basicNew: 2) basicAt: 1 put: 0; basicAt: 2 put: 0; yourself ].
		busy := {
			Task execute: [ ConformanceLayoutChangeTest count: 1 in: rounds until: stop wrong: wrong do: [ ConformanceLayoutChangeTest makeAndRead: class wrong: wrong ] ].
			Task execute: [ ConformanceLayoutChangeTest count: 2 in: rounds until: stop wrong: wrong do: [ ConformanceLayoutChangeTest copyAndRead: class wrong: wrong ] ].
			Task execute: [ | own | own := class basicNew: 3. own basicAt: 3 put: 0. ConformanceLayoutChangeTest count: 3 in: rounds until: stop wrong: wrong do: [ ConformanceLayoutChangeTest transact: own with: shared wrong: wrong ] ].
			Task execute: [ | own | own := class basicNew: 3. own basicAt: 3 put: 0. ConformanceLayoutChangeTest count: 4 in: rounds until: stop wrong: wrong do: [ ConformanceLayoutChangeTest transact: own with: shared wrong: wrong ] ].
			Task execute: [ ConformanceLayoutChangeTest count: 5 in: rounds until: stop wrong: wrong do: [ ConformanceLayoutChangeTest lend: class wrong: wrong ] ] }.
		added := (1 to: 8) collect: [ :index | 'added' , index printString ].
		[ added do: [ :each |
			| before |
			before := (1 to: 5) collect: [ :index | rounds at: index ].
			[ (1 to: 5) allSatisfy: [ :index | (rounds at: index) > (before at: index) or: [ (wrong at: 1) notNil ] ] ] whileFalse: [ Processor yield ].
			ConformanceLayoutChangeTest grow: class by: each ] ]
			ensure: [ stop at: 1 put: true ].
		busy do: [ :each | each observation value ].
		self assert: nil equals: (wrong at: 1).
		self assert: #('alpha' 'made') asArray , added asArray equals: (class instanceVariableNames collect: [ :each | each asString ]) asArray.
		"Every transaction counted once in both slots, whichever attempt of it was discarded."
		self assert: (rounds at: 3) + (rounds at: 4) equals: (shared basicAt: 1).
		self assert: (rounds at: 3) + (rounds at: 4) equals: (shared basicAt: 2).
		added do: [ :each | self assert: nil equals: (shared instVarNamed: each) ] ]
]

{ #category : #'tests - beside others' }
ConformanceLayoutChangeTest >> testWhatIsSeenOfOthersBesideChanges [
	"§31 beside §28.3: a worker waits for a change's event between two instructions, through more than one
	stop of the world, and collections move everything in between. What it has made known of the
	process that it runs has to stay right meanwhile: every diagnostic that reads it, a cancellation, a
	wait with a limit of time and every kind of collection go on beside one change after the other. Four
	changes are enough: with eight workers or more each run found an address that no collection renewed."
	self with: #normal do: [ :class |
		| stop wrong rounds busy |
		stop := SharedStorage size: 1 initial: false.
		wrong := SharedStorage size: 1 initial: nil.
		rounds := SharedStorage size: 7 initial: 0.
		busy := (1 to: 7) collect: [ :index |
			Task execute: [
				Processor activeProcess name: 'besideChanges' , index printString.
				ConformanceLayoutChangeTest count: index in: rounds until: stop wrong: wrong do: [
					ConformanceLayoutChangeTest perform: (#(#lookAtOthers: #lookAtOthers: #computeBeside: #computeBeside: #cancelBeside: #collectCopying: #collectOtherwise:) at: index) with: wrong ] ] ].
		[ 1 to: 4 do: [ :index | ConformanceLayoutChangeTest grow: class by: 'seen' , index printString ].
		"Each of them has come round beside the changes."
		[ (1 to: 7) allSatisfy: [ :index | (rounds at: index) > 0 or: [ (wrong at: 1) notNil ] ] ] whileFalse: [ Processor yield ] ]
			ensure: [ stop at: 1 put: true ].
		busy do: [ :each | each observation value ].
		self assert: nil equals: (wrong at: 1).
		self assert: 2 + 4 equals: class instSize ]
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> lookAtOthers: wrong [
	"Every diagnostic that tells of processes which other workers run."
	RuntimeDiagnostics processes do: [ :row |
		| name |
		name := row at: 2.
		self expect: (name isNil or: [ name isString or: [ name isSymbol ] ]) or: #nameOfAProcess in: wrong ].
	RuntimeDiagnostics workers.
	RuntimeDiagnostics attempts.
	RuntimeDiagnostics scopes.
	RuntimeDiagnostics leases.
	RuntimeDiagnostics actors.
	RuntimeDiagnostics waitChains.
	RuntimeDiagnostics ledgerCounts.
	Processor yield
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> computeBeside: wrong [
	| var sum |
	sum := 0.
	1 to: 2000 do: [ :index | sum := sum + index ].
	self expect: sum = 2001000 or: #sum in: wrong
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> cancelBeside: wrong [
	"A process that only a cancellation ends, and a wait that only its limit of time ends. Under the
	reference executor time stands as long as anybody runs."
	| endless |
	endless := Task execute: [ [ true ] whileTrue: [ self computeBeside: wrong ] ].
	(RuntimeDiagnostics workers at: 1) == #reference
		ifTrue: [ Processor yield ]
		ifFalse: [ Processor awaitEventAfter: Processor eventCount forMillis: 1 ].
	endless cancel.
	self
		expect: ([ endless observation value. #ended ] on: ProducerCancelled do: [ :e | e return: #cancelled ]) == #cancelled
		or: #notCancelled
		in: wrong
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> collectCopying: wrong [
	"One collection a turn, where one worker runs everybody."
	RuntimeDiagnostics collectGarbage.
	Processor yield
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> collectOtherwise: wrong [
	"In place, and with the region of frozen code made anew."
	RuntimeDiagnostics collectGarbageCompacting.
	Processor yield.
	RuntimeDiagnostics collectCodeGarbage.
	Processor yield
]

{ #category : #'tests - beside others' }
ConformanceLayoutChangeTest >> testTwoChangesAtOnce [
	"Two processes add variables to one class and to one of their own each, all at once. A change made
	up before another one's is refused with CodeChangeConflict and made up again, so none is lost."
	self with: #variable do: [ :class |
		self with: #normal do: [ :first |
			self with: #normal do: [ :second |
				| instance names |
				instance := (class basicNew: 1) alpha: #kept; basicAt: 1 put: #element; yourself.
				{
					Task execute: [ 1 to: 5 do: [ :index | ConformanceLayoutChangeTest grow: class by: 'left' , index printString; grow: first by: 'own' , index printString ] ].
					Task execute: [ 1 to: 5 do: [ :index | ConformanceLayoutChangeTest grow: class by: 'right' , index printString; grow: second by: 'own' , index printString ] ]
				} do: [ :each | each observation value ].
				names := class instanceVariableNames collect: [ :each | each asString ].
				self assert: 12 equals: names size.
				1 to: 5 do: [ :index |
					self assert: (names includes: 'left' , index printString).
					self assert: (names includes: 'right' , index printString) ].
				self assert: 7 equals: first instSize.
				self assert: 7 equals: second instSize.
				self assert: 12 equals: class instSize.
				self assert: #kept equals: instance alpha.
				self assert: #element equals: (instance basicAt: 1).
				self assert: nil equals: (instance instVarNamed: #right5) ] ] ]
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> grow: aClass by: aVariable [
	"Add the variable, made up anew as long as another change comes between."
	[ | epoch |
	epoch := RuntimeDiagnostics layoutEpoch.
	[ Behavior primReshape: {
		#classes -> { { aClass. (aClass instanceVariableNames copyWith: aVariable) } }.
		#layoutEpoch -> epoch }.
	false ] on: CodeChangeConflict do: [ :e | e return: true ] ] whileTrue
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> expect: aBoolean or: aSymbol in: wrong [
	aBoolean ifFalse: [ (wrong at: 1) ifNil: [ wrong at: 1 put: aSymbol ] ]
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> makeAndRead: aClass wrong: wrong [
	"Instances of several lengths, written and read by sends, by primitives and by variable."
	| made |
	made := (1 to: 20) collect: [ :index |
		| each |
		each := aClass basicNew: index \\ 4.
		each alpha: index.
		1 to: index \\ 4 do: [ :slot | each basicAt: slot put: index * 10 + slot ].
		each ].
	made doWithIndex: [ :each :index |
		self expect: each alpha = index or: #alpha in: wrong.
		self expect: (each instVarAt: 1) = index or: #instVarAt in: wrong.
		self expect: each basicSize = (index \\ 4) or: #basicSize in: wrong.
		self expect: each made isNil or: #made in: wrong.
		1 to: index \\ 4 do: [ :slot | self expect: (each basicAt: slot) = (index * 10 + slot) or: #basicAt in: wrong ] ]
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> copyAndRead: aClass wrong: wrong [
	"Shallow and deep copies, also of a resized one."
	| original |
	original := aClass basicNew: 5.
	original alpha: (Array with: #held).
	1 to: 5 do: [ :slot | original basicAt: slot put: slot ].
	1 to: 10 do: [ :round |
		| copy deep |
		copy := original shallowCopy.
		self expect: copy alpha == original alpha or: #shallowAlpha in: wrong.
		self expect: copy basicSize = 5 or: #shallowSize in: wrong.
		1 to: 5 do: [ :slot | self expect: (copy basicAt: slot) = slot or: #shallowSlot in: wrong ].
		copy basicResize: 2.
		self expect: copy basicSize = 2 or: #resized in: wrong.
		self expect: (copy basicAt: 2) = 2 or: #resizedSlot in: wrong.
		copy basicResize: 4.
		self expect: copy basicSize = 4 or: #grownAgain in: wrong.
		deep := original deepCopy.
		self expect: (deep alpha at: 1) == #held or: #deepAlpha in: wrong.
		self expect: (deep alpha == original alpha) not or: #deepIsShallow in: wrong.
		1 to: 5 do: [ :slot | self expect: (deep basicAt: slot) = slot or: #deepSlot in: wrong ] ]
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> transact: own with: shared wrong: wrong [
	"One transaction, in conflict with the other that counts: it writes an own object and a shared one in
	every part. What a discarded attempt wrote into the own one is taken back."
	| before |
	before := own basicAt: 3.
	Transaction atomic: [
		self expect: (own basicAt: 3) = before or: #notTakenBack in: wrong.
		self expect: (own alpha == #tentative) not or: #alphaNotTakenBack in: wrong.
		own alpha: #tentative.
		own basicAt: 1 put: #tentative; basicAt: 2 put: #tentative; basicAt: 3 put: #tentative.
		shared basicAt: 1 put: (shared basicAt: 1) + 1.
		shared basicAt: 2 put: (shared basicAt: 2) + 1.
		self expect: (shared basicAt: 1) = (shared basicAt: 2) or: #ownWrites in: wrong.
		own alpha: #counted.
		own basicAt: 3 put: before + 1 ].
	self expect: (own basicAt: 3) = (before + 1) or: #notWritten in: wrong
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> lend: aClass wrong: wrong [
	"Instances of a region, each lent exclusively to an invocation of a parallel collection, in whose hands
	the change meets them."
	| region instances parts collected |
	region := OwnedRegion create.
	instances := (1 to: 12) asArray collect: [ :index | region allocateDuring: [ (aClass basicNew: 2) alpha: index; basicAt: 2 put: index + 100; yourself ] ].
	parts := instances collect: [ :each | region registerSubregionContaining: (Array with: each) ].
	collected := instances
		parallelCollect: [ :each |
			each basicAt: 1 put: each alpha.
			each alpha: #lent.
			(each basicAt: 1) + (each basicAt: 2) ]
		under: (BorrowRequest exclusiveEach: parts).
	collected doWithIndex: [ :sum :index | self expect: sum = (index + index + 100) or: #collected in: wrong ].
	instances doWithIndex: [ :each :index |
		self expect: each alpha == #lent or: #lentAlpha in: wrong.
		self expect: (each basicAt: 1) = index or: #lentSlot in: wrong ]
]

{ #category : #'beside others' }
ConformanceLayoutChangeTest class >> count: index in: rounds until: stop wrong: wrong do: aBlock [
	"Evaluate aBlock again and again and count it. An error ends it and is what is wrong."
	[ [ stop at: 1 ] whileFalse: [
		aBlock value.
		rounds at: index put: (rounds at: index) + 1 ] ]
		on: Error
		do: [ :e |
			self expect: false or: e class name asString , ': ' , e messageText asString in: wrong.
			e return ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testAUnitWhoseClassHasChanged [
	"§4.17.4, §28.3: the instances lie elsewhere after the change, and with another length. What is in the region is
	judged all the same: the one that refers to storage of this process keeps the unit back for as long as it does."
	self with: #normal do: [ :class |
		| region root other unit actor try |
		region := OwnedRegion create.
		root := region allocateDuring: [ class new ].
		other := region allocateDuring: [ class new ].
		self class add: 'beta' to: class.
		root perform: #beta: with: 1.
		other perform: #beta: with: OrderedCollection new.
		actor := Actor spawn: class.
		try := [ :aUnit |
			[ actor reference request: #alpha: with: (TransferArgument root: root unit: aUnit).
				#accepted ]
					on: BoundaryViolation
					do: [ :e | e return: #BoundaryViolation ] ].
		unit := TransferUnit define: region.
		self assert: #BoundaryViolation equals: (try value: unit).
		unit unseal.
		other perform: #beta: with: 2.
		self assert: #accepted equals: (try value: (TransferUnit define: region)).
		self assert: 1 equals: (actor reference request: #made) value.
		self assert: #OwnershipError equals: (self class refusalOf: [ other perform: #beta ]).
		actor close ]
]

{ #category : #tests }
ConformanceLayoutChangeTest >> testAUnitWhoseClassHasLostAVariable [
	"§4.17.4, §28.3: the object that this process holds, and the root doesn't lead to, refers to storage of this process by
	its first variable alone. The others have other slot numbers once that is removed. So the unit stays before the change
	and goes after it."
	self with: #normal do: [ :class |
		| region root other actor outcomes try |
		region := OwnedRegion create.
		root := region allocateDuring: [ class new ].
		other := region allocateDuring: [ class new ].
		self class add: 'beta' to: class.
		other alpha: OrderedCollection new.
		other perform: #beta: with: #stays.
		actor := Actor spawn: class.
		outcomes := OrderedCollection new.
		try := [ | tried |
			tried := TransferUnit define: region.
			outcomes add: ([ actor reference request: #beta: with: (TransferArgument root: root unit: tried).
				#accepted ]
					on: BoundaryViolation
					do: [ :e | tried unseal. e return: #BoundaryViolation ]) ].
		try value.
		self class remove: 'alpha' from: class methods: #().
		self assert: #stays equals: (other perform: #beta).
		try value.
		self assert: #(#BoundaryViolation #accepted) asArray equals: outcomes asArray.
		actor close ]
]
