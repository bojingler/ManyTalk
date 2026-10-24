"SystemChangeNotifier (ADR-014 §5, ADR-017 J): the code-modification methods — addSelector:withMethod:, removeSelector:, Smalltalk at:put:, ValueClass named:... — announce every change that succeeded as an immutable SystemChange (kind, class name, side, selector, code-modification epoch) to the notifier actor, which offers it to its subscribers in acceptance order: SharedQueues and actors. A change that fails is not announced; flush answers once the notifier has handled what was notified before. The changes are reference-free values (ADR-016 §2), so they cross into every subscriber. Every test that subscribes withdraws its subscription."
Class {
	#name : #SystemChangeNotifierTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
SystemChangeNotifierTest >> changesDuring: aBlock [
	"The changes a fresh queue subscribed around aBlock received, once the notifier handled everything notified meanwhile."
	| queue changes |
	queue := SharedQueue new: 32.
	SystemChangeNotifier subscribe: queue reference.
	[ aBlock value.
	  SystemChangeNotifier flush ] ensure: [ SystemChangeNotifier unsubscribe: queue reference ].
	changes := OrderedCollection new.
	[ queue isEmpty ] whileFalse: [ changes add: queue next ].
	^ changes
]

{ #category : #tests }
SystemChangeNotifierTest >> testTheNotifierIsAnActorTheImageCarries [
	| service |
	service := SystemChangeNotifier service.
	self assert: (service isKindOf: ActorReference).
	self assert: 'SystemChangeNotifier' equals: service name.
	self assert: service isAccepting.
	self assert: (RuntimeDiagnostics isSealed: SystemChangeNotifier)
]

{ #category : #tests }
SystemChangeNotifierTest >> testMethodChangesAreAnnouncedInOrder [
	| changes added changed removed classSide |
	changes := self changesDuring: [
		SystemChangeFixture addSelector: #announced withMethod: SystemChangeFixture >> #original.
		SystemChangeFixture addSelector: #announced withMethod: SystemChangeFixture >> #alternative.
		SystemChangeFixture removeSelector: #announced.
		SystemChangeFixture class addSelector: #announcedToo withMethod: SystemChangeFixture class >> #classOriginal.
		SystemChangeFixture class removeSelector: #announcedToo ].
	self assert: 5 equals: changes size.
	added := changes at: 1.
	changed := changes at: 2.
	removed := changes at: 3.
	classSide := changes at: 4.
	self assert: (added isKindOf: SystemChange).
	self assert: #methodAdded equals: added kind.
	self assert: #SystemChangeFixture equals: added className.
	self assert: #instance equals: added side.
	self assert: #announced equals: added selector.
	self assert: added isMethodChange.
	self assert: #methodChanged equals: changed kind.
	self assert: #methodRemoved equals: removed kind.
	self assert: #class equals: classSide side.
	self assert: #announcedToo equals: classSide selector.
	self assert: #methodRemoved equals: (changes at: 5) kind.
	self assert: added epoch < changed epoch.
	self assert: changed epoch < removed epoch.
	self assert: removed epoch < classSide epoch.
	self assert: (changes at: 5) epoch <= RuntimeDiagnostics codeModificationEpoch.
	self deny: (SystemChangeFixture includesSelector: #announced)
]

{ #category : #tests }
SystemChangeNotifierTest >> testRemembersTheEpochOfEachMethodsLastChange [
	"lastChangeEpochOf:side:selector: (slice WS-C8.1; PackageManager's staleness check, ADR-021 C.2): a request answered after every change notified before it, so the epoch of a method's last published change — an addition, a replacement, a removal — is there at once, per class, side and selector; nil for a method that never changed."
	| added removed |
	added := self changesDuring: [
		SystemChangeFixture addSelector: #remembered withMethod: SystemChangeFixture >> #original.
		SystemChangeFixture addSelector: #remembered withMethod: SystemChangeFixture >> #alternative ].
	self assert: (added at: 2) epoch equals: (SystemChangeNotifier lastChangeEpochOf: #SystemChangeFixture side: #instance selector: #remembered).
	self assert: (SystemChangeNotifier lastChangeEpochOf: #SystemChangeFixture side: #class selector: #remembered) isNil.
	self assert: (SystemChangeNotifier lastChangeEpochOf: #SystemChangeFixture side: #instance selector: #neverChangedAnywhere) isNil.
	removed := self changesDuring: [ SystemChangeFixture removeSelector: #remembered ].
	self assert: removed first epoch equals: (SystemChangeNotifier lastChangeEpochOf: 'SystemChangeFixture' side: #instance selector: 'remembered').
	self assert: removed first epoch > (added at: 2) epoch
]

{ #category : #tests }
SystemChangeNotifierTest >> testAFailedChangeIsNotAnnounced [
	| changes |
	changes := self changesDuring: [
		self should: [ SystemChangeFixture removeSelector: #neverInstalled ] raise: KeyNotFound ].
	self assert: changes isEmpty
]

{ #category : #tests }
SystemChangeNotifierTest >> testGlobalBindingsAreAnnounced [
	| changes change |
	changes := self changesDuring: [ Smalltalk at: #SystemChangeNotifierTestScratch put: 3 ].
	self assert: 1 equals: changes size.
	change := changes first.
	self assert: #globalBound equals: change kind.
	self assert: #SystemChangeNotifierTestScratch equals: change className.
	self assert: change side isNil.
	self assert: change selector isNil.
	self deny: change isMethodChange
]

{ #category : #tests }
SystemChangeNotifierTest >> testValueClassDeclarationsAreAnnounced [
	| var class changes |
	changes := self changesDuring: [ class := ValueClass named: #SystemChangeTestPoint fields: #(#x #y) ].
	self assert: 1 equals: changes size.
	self assert: #classDeclared equals: changes first kind.
	self assert: #SystemChangeTestPoint equals: changes first className.
	self assert: class name equals: #SystemChangeTestPoint
]

{ #category : #tests }
SystemChangeNotifierTest >> testChangesAreReferenceFreeValues [
	"ADR-016 §2: a change holds Symbols and an Integer only, so it is reference-free and crosses every boundary without a walk."
	| change |
	change := SystemChange kind: #methodAdded behavior: SystemChangeFixture selector: #original.
	self assert: change isValue.
	self assert: (RuntimeDiagnostics isReferenceFree: change).
	self assert: change equals: (SystemChange kind: #methodAdded className: #SystemChangeFixture side: #instance selector: #original epoch: change epoch).
	self assert: (change printString includesSubstring: 'SystemChangeFixture >> #original')
]

{ #category : #tests }
SystemChangeNotifierTest >> testActorSubscribersReceiveChanges [
	| log subscriber entries |
	log := SharedStorage size: 8 initial: 0.
	subscriber := (Actor spawn: ServiceSubscriberFixture with: (ActorSpec build: [ :spec |
		spec name: 'changeSubscriber'; arguments: log ])) reference.
	SystemChangeNotifier subscribe: subscriber.
	[ SystemChangeFixture addSelector: #announcedToAnActor withMethod: SystemChangeFixture >> #original.
	  SystemChangeFixture removeSelector: #announcedToAnActor.
	  SystemChangeNotifier flush ] ensure: [ SystemChangeNotifier unsubscribe: subscriber ].
	(subscriber request: #yourself) value.
	entries := (1 to: (log at: 1)) collect: [ :i | log at: i + 1 ].
	self assert: 2 equals: entries size.
	self assert: #(#methodAdded #methodRemoved) equals: (entries collect: [ :each | each kind ]) asArray
]

{ #category : #tests }
SystemChangeNotifierTest >> testOnlyActorsAndQueuesSubscribe [
	self should: [ SystemChangeNotifier subscribe: [ :change | change ] ] raise: InvalidArgument.
	self should: [ SystemChangeNotifier subscribe: #nobody ] raise: InvalidArgument
]
