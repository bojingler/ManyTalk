"The dependency registry (ADR-035 K.2, K5 (a); the administrator's decision D140; slice WS-MV1): CodeAspect values naming code by place and the aspects a change touches — a method change its method, its protocols when a selector came or went or its category changed, its implementors when it came or went, the senders and references its methods' literal frames name, its class and its package; a class change and a package change theirs —; CodeAspect >> addDependent: registering a CodeDependent with SystemChangeNotifier's registry, which delivers a change to each dependent of an aspect it touches once, as the triple { kind. change. aspect } on a queue or update:with:from: to an actor (ServiceSubscriberFixture); the owner's own change not delivered and re-basing its registration; a change between a read and its registration delivered at once, a base older than the ring a gap at once; the bounds — a class's parts coarsened to the class, then the oldest implicit registration dropped and the owner told —; a full queue told by one gap mark; a removed target's registrations ended with its removal, an owner's by releaseDependent:; and a change no record announced a gap for every dependent. Every test releases its dependent and removes what it installed on SystemChangeFixture; the bounds and the ring use a notifier of the test's own, as a plain object."
Class {
	#name : #CodeRegistryTest,
	#superclass : #TestCase,
	#instVars : [ 'queue', 'dependent' ],
	#category : 'Kernel-Tests'
}

{ #category : #running }
CodeRegistryTest >> setUp [
	queue := SharedQueue new: 16.
	dependent := CodeDependent owner: 'test ', (Array new: 1) identityHash printString notifying: queue reference limit: 50
]

{ #category : #running }
CodeRegistryTest >> tearDown [
	SystemChangeNotifier releaseDependent: dependent.
	#(#registered #unrelated #between #ending #own #full1 #full2 #full3 #unannounced) do: [ :each |
		(SystemChangeFixture includesSelector: each) ifTrue: [ SystemChangeFixture privateRemoveSelector: each ] ].
	SystemChangeNotifier flush
]

{ #category : #support }
CodeRegistryTest >> drain [
	"What the dependent's queue holds, taken off it, once the notifier handled everything sent before."
	^ self drain: queue
]

{ #category : #support }
CodeRegistryTest >> drain: aQueue [
	| items |
	SystemChangeNotifier latestSeq.
	items := OrderedCollection new.
	[ aQueue isEmpty ] whileFalse: [ items add: aQueue next ].
	^ items
]

{ #category : #support }
CodeRegistryTest >> install: aSelector [
	SystemChangeFixture addSelector: aSelector withMethod: SystemChangeFixture >> #original
]

{ #category : #'tests - aspects' }
CodeRegistryTest >> testAspectsAreValuesNamingCodeByPlace [
	"K.2's aspects: values of names, equal when they name the same place; K.2's example; the coarse aspect a part of a class coarsens to; an unknown kind refused."
	| aspect |
	aspect := CodeAspect method: #area class: #Shape side: #instance.
	self assert: aspect equals: (CodeAspect method: 'area' class: 'Shape' side: #instance).
	self deny: aspect = (CodeAspect method: #area class: #Shape side: #class).
	self assert: #method equals: aspect kind.
	self assert: aspect isValue.
	self assert: (CodeAspect wholeClass: #Shape) equals: aspect coarse.
	self assert: (CodeAspect wholePackage: #Shapes) equals: (CodeAspect wholePackage: #Shapes) coarse.
	self assert: (aspect printString includesSubstring: 'Shape #area').
	self assert: 12 equals: CodeAspect kinds size.
	self should: [ CodeAspect kind: #nothing className: nil side: nil selector: nil package: nil ] raise: InvalidArgument.
	self should: [ CodeAspect method: #area class: #Shape side: #both ] raise: InvalidArgument
]

{ #category : #'tests - aspects' }
CodeRegistryTest >> testAMethodChangeTouchesItsAspects [
	"K.2's matching for a method: its method, its protocols and implementors when its selector came, the senders of what its literal frame names and the references to the classes it names (a global that is no class, Transcript, is no class reference), its class and its package; a replacement under the same category touches neither protocols nor implementors, one under another category the protocols."
	| method other moved added changed recategorised |
	method := Compiler compile: 'touching ^ Transcript show: OrderedCollection new printString' in: SystemChangeFixture classified: #probes.
	other := Compiler compile: 'touching ^ 3' in: SystemChangeFixture classified: #probes.
	moved := Compiler compile: 'touching ^ 4' in: SystemChangeFixture classified: #moved.
	added := CodeAspect aspectsTouchedBy: (SystemChange installed: method in: SystemChangeFixture selector: #touching replacing: nil since: 0) packageOf: [ :each | nil ].
	self assert: (CodeAspect method: #touching class: #SystemChangeFixture side: #instance) equals: added first.
	self assert: (added includes: (CodeAspect protocolsOf: #SystemChangeFixture side: #instance)).
	self assert: (added includes: (CodeAspect implementorsOf: #touching)).
	self assert: (added includes: (CodeAspect sendersOf: #show:)).
	self assert: (added includes: (CodeAspect referencesTo: #OrderedCollection)).
	self deny: (added includes: (CodeAspect referencesTo: #Transcript)).
	self assert: (added includes: (CodeAspect wholeClass: #SystemChangeFixture)).
	self assert: (added includes: (CodeAspect wholePackage: #'Kernel-Tests')).
	changed := CodeAspect aspectsTouchedBy: (SystemChange installed: other in: SystemChangeFixture selector: #touching replacing: method since: 0) packageOf: [ :each | nil ].
	self deny: (changed includes: (CodeAspect protocolsOf: #SystemChangeFixture side: #instance)).
	self deny: (changed includes: (CodeAspect implementorsOf: #touching)).
	self assert: (changed includes: (CodeAspect sendersOf: #show:)) description: 'the senders list that listed the replaced method'.
	recategorised := CodeAspect aspectsTouchedBy: (SystemChange installed: moved in: SystemChangeFixture selector: #touching replacing: other since: 0) packageOf: [ :each | nil ].
	self assert: (recategorised includes: (CodeAspect protocolsOf: #SystemChangeFixture side: #instance))
]

{ #category : #'tests - aspects' }
CodeRegistryTest >> testClassAndPackageChangesTouchTheirAspects [
	"K.2's matching for a class change — its definition, comment, its package's classes, the class and the package — and for a package change — its record, the packages, its classes and the package."
	| classChange packageChange |
	classChange := CodeAspect aspectsTouchedBy: (SystemChange kind: #classChanged ofClass: SystemChangeFixture since: 0 advances: 1) packageOf: [ :each | nil ].
	self assert: ((Array
		with: (CodeAspect definitionOf: #SystemChangeFixture)
		with: (CodeAspect commentOf: #SystemChangeFixture)
		with: (CodeAspect classesOf: #'Kernel-Tests')
		with: (CodeAspect wholeClass: #SystemChangeFixture)
		with: (CodeAspect wholePackage: #'Kernel-Tests')) allSatisfy: [ :each | classChange includes: each ]).
	packageChange := CodeAspect aspectsTouchedBy: (SystemChange kind: #packageDefined package: #Shapes) packageOf: [ :each | nil ].
	self assert: ((Array
		with: (CodeAspect packageRecordOf: #Shapes)
		with: CodeAspect packages
		with: (CodeAspect classesOf: #Shapes)
		with: (CodeAspect wholePackage: #Shapes)) allSatisfy: [ :each | packageChange includes: each ])
]

{ #category : #'tests - delivery' }
CodeRegistryTest >> testADependentIsToldOfAChangeToWhatItRegistered [
	"addDependent: (K5 (a)): a change of the registered method reaches the dependent's queue as { #method. the change. the aspect }, once; a change of another method does not."
	| aspect items triple |
	aspect := CodeAspect method: #registered class: #SystemChangeFixture side: #instance.
	aspect addDependent: dependent.
	self install: #unrelated.
	self install: #registered.
	items := self drain.
	self assert: 1 equals: items size.
	triple := items first.
	self assert: #method equals: (triple at: 1).
	self assert: #methodAdded equals: (triple at: 2) kind.
	self assert: #registered equals: (triple at: 2) selector.
	self assert: (triple at: 2) seq notNil.
	self assert: aspect equals: (triple at: 3)
]

{ #category : #'tests - delivery' }
CodeRegistryTest >> testAnActorDependentReceivesUpdateWithFrom [
	"An actor dependent receives VisualWorks' update: aKind with: aChange from: anAspect, one way."
	| log actor actorDependent aspect entries |
	log := SharedStorage size: 8 initial: 0.
	actor := (Actor spawn: ServiceSubscriberFixture with: (ActorSpec build: [ :spec |
		spec name: 'codeDependent'; arguments: log ])) reference.
	actorDependent := CodeDependent owner: 'actor ', (Array new: 1) identityHash printString notifying: actor limit: 10.
	aspect := CodeAspect wholeClass: #SystemChangeFixture.
	[ aspect addDependent: actorDependent.
	  self install: #registered.
	  SystemChangeNotifier latestSeq.
	  (actor request: #yourself) value ]
		ensure: [ SystemChangeNotifier releaseDependent: actorDependent ].
	entries := (1 to: (log at: 1)) collect: [ :i | log at: i + 1 ].
	self assert: 1 equals: entries size.
	self assert: #class equals: (entries first at: 1).
	self assert: #registered equals: (entries first at: 2) selector.
	self assert: aspect equals: (entries first at: 3)
]

{ #category : #'tests - delivery' }
CodeRegistryTest >> testTheOwnersOwnChangeIsNotDeliveredAndRebasesItsRegistration [
	"K.2: a workspace's own change notifies it not — its tool request or its evaluation, the record's writer naming its owner — and re-bases its registration to the change's seq."
	| aspect latest |
	aspect := CodeAspect method: #own class: #SystemChangeFixture side: #instance.
	aspect addDependent: dependent base: 0.
	self drain.
	ChangeJournal writer: dependent owner during: [ self install: #own ].
	ChangeJournal writer: 'evaluation in ', dependent owner during: [ SystemChangeFixture addSelector: #own withMethod: SystemChangeFixture >> #alternative ].
	latest := SystemChangeNotifier latestSeq.
	self assert: #() asArray equals: self drain asArray.
	self assert: latest equals: ((SystemChangeNotifier registrationOf: aspect for: dependent) at: 1).
	self install: #own.
	self assert: 1 equals: self drain size
]

{ #category : #'tests - delivery' }
CodeRegistryTest >> testAChangeBetweenTheReadAndTheRegistrationIsDeliveredAtOnce [
	"K.2: a registration whose base is older than the last change of its aspect — a change between the read and the registration — is notified at once; one from after the change is not."
	| base aspect items |
	aspect := CodeAspect method: #between class: #SystemChangeFixture side: #instance.
	base := SystemChangeNotifier latestSeq.
	self install: #between.
	aspect addDependent: dependent base: base.
	items := self drain.
	self assert: 1 equals: items size.
	self assert: #between equals: (items first at: 2) selector.
	aspect removeDependent: dependent.
	aspect addDependent: dependent base: SystemChangeNotifier latestSeq.
	self assert: #() asArray equals: self drain asArray
]

{ #category : #'tests - delivery' }
CodeRegistryTest >> testABaseOlderThanTheRingIsAGapAtOnce [
	"A base older than the ring cannot be told what it missed: a gap mark at once; a base the ring still reaches gets the change (a notifier of the test's own, its ring of two)."
	| notifier aspect var items |
	notifier := SystemChangeNotifier new ringCapacity: 2.
	1 to: 4 do: [ :i | notifier changed: (SystemChange kind: #globalBound className: #CodeRegistryRingProbe side: nil selector: nil epoch: i) ].
	aspect := CodeAspect referencesTo: #CodeRegistryRingProbe.
	notifier register: aspect for: dependent base: 0 implicit: true.
	items := self drain: queue.
	self assert: #(1) asArray equals: items asArray.
	notifier register: aspect for: dependent base: 3 implicit: true.
	items := self drain: queue.
	self assert: 1 equals: items size.
	self assert: 4 equals: (items first at: 2) seq
]

{ #category : #'tests - bounds' }
CodeRegistryTest >> testTheBoundsCoarsenToTheClassThenDropTheOldestImplicit [
	"K.2's bounds, a dependent holding three: a fourth registration coarsens the two methods of one class to the class (more notices, never fewer); a fifth, with no class to coarsen, drops the oldest implicit registration — an explicit one stays — and the owner is told { #dropped. 1. nil }; a method of the coarsened class is covered, not registered again."
	| notifier small register items |
	notifier := SystemChangeNotifier new.
	small := CodeDependent owner: 'bounded' notifying: queue reference limit: 3.
	register := [ :aspect :implicit | notifier register: aspect for: small base: nil implicit: implicit ].
	register value: (CodeAspect method: #a class: #A side: #instance) value: true.
	register value: (CodeAspect method: #b class: #A side: #instance) value: true.
	register value: (CodeAspect method: #c class: #B side: #instance) value: false.
	register value: (CodeAspect method: #d class: #C side: #instance) value: true.
	self assert: { { #method. 2 }. { #class. 1 } } equals: ((notifier registrationsOf: small) collect: [ :each | each asArray ]) asArray.
	self assert: (notifier registrationOf: (CodeAspect method: #a class: #A side: #instance) for: small) isNil.
	self assert: (notifier registrationOf: (CodeAspect wholeClass: #A) for: small) notNil.
	register value: (CodeAspect method: #e class: #D side: #instance) value: true.
	self assert: (notifier registrationOf: (CodeAspect method: #d class: #C side: #instance) for: small) isNil.
	self assert: (notifier registrationOf: (CodeAspect method: #c class: #B side: #instance) for: small) notNil.
	items := self drain: queue.
	self assert: { { #dropped. 1. nil } } equals: (items collect: [ :each | each asArray ]) asArray.
	register value: (CodeAspect method: #z class: #A side: #instance) value: true.
	self assert: 3 equals: notifier registry size
]

{ #category : #'tests - bounds' }
CodeRegistryTest >> testAFullQueueIsToldByOneGapMark [
	"K.2: a dependent holds at most its queue's capacity of undelivered notices — a workspace's noticeLimit —; the queue keeps its last place for a gap mark, put at once when a notice does not fit (the review of slice WS-MV1, m1), and what it misses after that is told by a further mark once there is room."
	| small smallDependent var items |
	small := SharedQueue new: 2.
	smallDependent := CodeDependent workspace: 'w', (Array new: 1) identityHash printString notifying: small reference.
	self assert: 100 equals: CodeDependent noticeLimit.
	[ (CodeAspect wholeClass: #SystemChangeFixture) addDependent: smallDependent.
	  self install: #full1.
	  self install: #full2.
	  self install: #full3.
	  items := self drain: small.
	  self assert: 2 equals: items size.
	  self assert: #full1 equals: (items first at: 2) selector.
	  self assert: 1 equals: items last.
	  SystemChangeNotifier flush.
	  items := self drain: small.
	  self assert: #(1) asArray equals: items asArray ]
		ensure: [ SystemChangeNotifier releaseDependent: smallDependent ]
]

{ #category : #'tests - ending' }
CodeRegistryTest >> testRegistrationsEndWithTheirTargetOrTheirOwner [
	"K.2: a removed method's registration ends once its removal was delivered; releaseDependent: ends every registration of an owner (a workspace's close, a tab's retirement); registrationsOf: counts an owner's registrations by kind."
	| aspect items |
	aspect := CodeAspect method: #ending class: #SystemChangeFixture side: #instance.
	aspect addDependent: dependent.
	self install: #ending.
	SystemChangeFixture removeSelector: #ending.
	items := self drain.
	self assert: #(#methodAdded #methodRemoved) asArray equals: (items collect: [ :each | (each at: 2) kind ]) asArray.
	self assert: (SystemChangeNotifier registrationOf: aspect for: dependent) isNil.
	(CodeAspect wholeClass: #SystemChangeFixture) addDependent: dependent.
	(CodeAspect sendersOf: #original) addDependent: dependent.
	self assert: { { #senders. 1 }. { #class. 1 } } equals: ((SystemChangeNotifier registrationsOf: dependent) collect: [ :each | each asArray ]) asArray.
	SystemChangeNotifier releaseDependent: dependent owner.
	self assert: #() asArray equals: (SystemChangeNotifier registrationsOf: dependent)
]

{ #category : #'tests - ending' }
CodeRegistryTest >> testAChangeNoRecordAnnouncesIsAGapForEveryDependent [
	"The backstop (K.2): a change through a primitive method a program compiled under its own name announces nothing; the notifier's first flush that sees it tells every dependent by a gap mark (the review of slice WS-MV1, M1), so that it reads again what it depends on."
	| var items |
	(CodeAspect wholeClass: #SystemChangeFixture) addDependent: dependent.
	[ SystemChangeFixture class
		addSelector: #sneakInstall:with:
		withMethod: (Compiler compile: 'sneakInstall: aSelector with: aMethod <primitive: #behaviorInstallMethod> ^ nil' in: SystemChangeFixture class classified: #probes).
	  SystemChangeNotifier flush.
	  self drain.
	  SystemChangeFixture sneakInstall: #unannounced with: SystemChangeFixture >> #original.
	  SystemChangeNotifier flush.
	  items := self drain.
	  self assert: #(1) asArray equals: items asArray ]
		ensure: [ (SystemChangeFixture class includesSelector: #sneakInstall:with:) ifTrue: [ SystemChangeFixture class removeSelector: #sneakInstall:with: ] ]
]

{ #category : #'tests - aspects' }
CodeRegistryTest >> testAClassRecordTouchesTheListsOfItsMethods [
	"The review of slice WS-MV1, m2: a class's definition, new version or removal adds, replaces or removes methods, so its record touches the implementors, senders and references lists those methods are in — here SystemChangeFixture's: the implementors of #original, the senders of what #original names —, the new version's replaced class's as well."
	| defined versioned |
	defined := CodeAspect aspectsTouchedBy: (SystemChange kind: #classDefined ofClass: SystemChangeFixture replacing: nil since: 0 advances: 1) packageOf: [ :each | nil ].
	self assert: (defined includes: (CodeAspect implementorsOf: #original)).
	self assert: (defined includes: (CodeAspect implementorsOf: #classOriginal)).
	versioned := CodeAspect aspectsTouchedBy: (SystemChange kind: #classVersioned ofClass: ServiceSubscriberFixture replacing: SystemChangeFixture since: 0 advances: 1) packageOf: [ :each | nil ].
	self assert: (versioned includes: (CodeAspect implementorsOf: #original)).
	self assert: (versioned includes: (CodeAspect implementorsOf: #systemChanged:)).
	self assert: (versioned includes: (CodeAspect sendersOf: #note:)).
	self deny: ((CodeAspect aspectsTouchedBy: (SystemChange kind: #classChanged ofClass: SystemChangeFixture since: 0 advances: 1) packageOf: [ :each | nil ]) includes: (CodeAspect implementorsOf: #original))
]

{ #category : #'tests - packages' }
CodeRegistryTest >> testAnExtensionCategorysPackageIsLookedUpByItsCandidatesAlone [
	"Slice WS-K46 (WS-SL1c's finding: packageOfCategory: walked every name the registry knew, so that the names a soak piled up made every extension method's record slower): an extension category's package is looked up by its candidates alone — the text after the star, then each prefix of it that ends before a hyphen, longest first, up to the first the registry knows (knowsPackageNamed:, counted by CodeRegistryCountingFixture) —, however many names it knows (three hundred more here); a category that is no extension's asks nothing. Its answer is the walk's over every name, the longest known name that fits (walkedPackageOf:in:), and a removal's record forgets the name."
	| registry |
	registry := CodeRegistryCountingFixture new.
	1 to: 300 do: [ :index | registry notePackagesOf: (SystemChange kind: #packageDefined package: ('K46Many' , index printString) asSymbol) ].
	registry notePackagesOf: (SystemChange kind: #packageDefined package: #'K46Many-Deep').
	self assert: #'K46Many-Deep' equals: (registry packageOfCategory: #'*K46Many-Deep-probes').
	self assert: #('K46Many-Deep-probes' 'K46Many-Deep') asArray equals: registry asked asArray.
	registry forget.
	self assert: #'Kernel-Tests' equals: (registry packageOfCategory: '*Kernel-Tests').
	self assert: #('Kernel-Tests') asArray equals: registry asked asArray.
	registry forget.
	self assert: nil equals: (registry packageOfCategory: #'*K46None-a-b').
	self assert: #('K46None-a-b' 'K46None-a' 'K46None') asArray equals: registry asked asArray.
	registry forget.
	self assert: nil equals: (registry packageOfCategory: #accessing).
	self assert: nil equals: (registry packageOfCategory: nil).
	self assert: 0 equals: registry asked size.
	#(#'*K46Many-Deep-probes' #'*K46Many12-x' #'*K46Many12' #'*Kernel-Tests-probes' #'*SUnit' #'*K46Many' #'*' #'*-' #'*-x' #'*Kernel-' ) do: [ :each |
		self assert: (self walkedPackageOf: each in: registry) equals: (registry packageOfCategory: each) ].
	registry notePackagesOf: (SystemChange kind: #packageRemoved package: #'K46Many-Deep').
	self assert: nil equals: (registry packageOfCategory: #'*K46Many-Deep-probes')
]

{ #category : #support }
CodeRegistryTest >> walkedPackageOf: aCategory in: aRegistry [
	"The package of an extension category as packageOfCategory: found it before slice WS-K46, by a walk over every name aRegistry knows: the longest that fits, *Package or *Package-protocol."
	| text var best |
	text := aCategory asString.
	(text notEmpty and: [ text first = $* ]) ifFalse: [ ^ nil ].
	best := nil.
	aRegistry packageNames do: [ :name |
		((text = ('*' , name) or: [ text beginsWith: '*' , name , '-' ]) and: [ best isNil or: [ name size > best size ] ])
			ifTrue: [ best := name ] ].
	^ best ifNotNil: [ :each | each asSymbol ]
]

{ #category : #'tests - delivery' }
CodeRegistryTest >> testTheDependentIsTheView [
	"K.2 (the review of slice WS-MV1, m4): a tab's views are dependents of their own — one view's removeDependent: never drops another view's registration, each view's notice names it —, counted within the tab's limit, and releasing the tab ends every view's."
	| number left right aspect var items |
	number := (Array new: 1) identityHash.
	left := CodeDependent tab: number view: 'left' notifying: queue reference.
	right := CodeDependent tab: number view: #right notifying: queue reference.
	aspect := CodeAspect method: #registered class: #SystemChangeFixture side: #instance.
	[ aspect addDependent: left.
	  aspect addDependent: right.
	  aspect removeDependent: left.
	  self install: #registered.
	  items := self drain.
	  self assert: 1 equals: items size.
	  self assert: 'right' equals: (items first at: 4).
	  self assert: (SystemChangeNotifier registrationOf: aspect for: left) isNil.
	  self assert: (SystemChangeNotifier registrationOf: aspect for: right) notNil.
	  (CodeAspect wholeClass: #SystemChangeFixture) addDependent: left.
	  self assert: { { #method. 1 }. { #class. 1 } } equals: ((SystemChangeNotifier registrationsOf: left owner) collect: [ :each | each asArray ]) asArray.
	  SystemChangeNotifier releaseDependent: (CodeDependent tab: number notifying: queue reference).
	  self assert: #() asArray equals: (SystemChangeNotifier registrationsOf: left owner) ]
		ensure: [ SystemChangeNotifier releaseDependent: left owner ]
]

{ #category : #tests }
CodeRegistryTest >> testManyFilesOnDiskAreNoGapForAWorkspace [
	"One of many files that changed on disk at once is told to a workspace without a gap mark, however full its queue is: the last of them waits for room. A tab is told of each, and by a mark of those that had none."
	| registry queues change told |
	registry := CodeRegistry new.
	queues := { 'workspace w1'. 'browser session 1' } collect: [ :owner |
		| queue |
		queue := SharedQueue new: 5.
		registry register: (CodeAspect wholePackage: #Many) for: (CodeDependent owner: owner notifying: queue reference limit: 10) base: nil implicit: false ring: #() latest: 0.
		queue ].
	change := [ :number | registry deliver: (SystemChange onDisk: #classOnDisk className: ('Many', number printString) asSymbol side: nil selector: nil package: #Many source: 'x' category: nil imageSource: nil mark: #many) ].
	1 to: 20 do: change.
	told := queues collect: [ :queue | | items |
		items := OrderedCollection new.
		[ queue isEmpty ] whileFalse: [ items add: queue next ].
		registry flushGaps.
		[ queue isEmpty ] whileFalse: [ items add: queue next ].
		items collect: [ :each | each isInteger ifTrue: [ each ] ifFalse: [ (each at: 2) className ] ] ].
	self assert: #(#Many1 #Many2 #Many3 #Many4 #Many20) asArray equals: (told at: 1) asArray.
	self assert: 16 equals: ((told at: 2) select: [ :each | each isInteger ]) sum
]
