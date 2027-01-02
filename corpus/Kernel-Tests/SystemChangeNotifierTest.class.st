"SystemChangeNotifier (ADR-014 §5, ADR-017 J): the code-modification methods — addSelector:withMethod:, removeSelector:, Smalltalk at:put:, ValueClass named:... — announce every change that succeeded as an immutable SystemChange (kind, class name, side, selector, code-modification epoch) to the notifier actor, which offers it to its subscribers in acceptance order: SharedQueues and actors. A change that fails is not announced; flush answers once the notifier has handled what was notified before. The changes are reference-free values (ADR-016 §2), so they cross into every subscriber. Every test that subscribes withdraws its subscription.

Since slice WS-MV1 (ADR-035 K.2, K.3): the stream — every record numbered in acceptance order (seq), naming its package and its writer, the ring replaying what it keeps and telling what it no longer has as a gap (a plain notifier with a small ring), subscribeCountingGaps:since: replaying and subscribing in one turn —; the code-modification primitives' own selectors announcing, each its record with the epoch before and one advance; and the backstop, a change through a private primitive method, which announces nothing, told to a counting subscriber as a gap mark at the second flush."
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
	self assert: #(#methodAdded #methodRemoved) asArray equals: (entries collect: [ :each | each kind ]) asArray
]

{ #category : #tests }
SystemChangeNotifierTest >> testOnlyActorsAndQueuesSubscribe [
	self should: [ SystemChangeNotifier subscribe: [ :change | change ] ] raise: InvalidArgument.
	self should: [ SystemChangeNotifier subscribe: #nobody ] raise: InvalidArgument
]

{ #category : #support }
SystemChangeNotifierTest >> drain: aQueue [
	"What aQueue holds, taken off it."
	| items |
	items := OrderedCollection new.
	[ aQueue isEmpty ] whileFalse: [ items add: aQueue next ].
	^ items
]

{ #category : #support }
SystemChangeNotifierTest >> freshName: aPrefix [
	"A class name no other test uses."
	^ (aPrefix, (Array new: 1) identityHash printString, 'x') asSymbol
]

{ #category : #'tests - stream' }
SystemChangeNotifierTest >> testRecordsAreNumberedInAcceptanceOrder [
	"seq (ADR-035 K.3; slice WS-MV1): every record the notifier publishes carries its number, its published count, consecutive in acceptance order; flush and latestSeq answer the last; changesSince: answers the records after a seq."
	| changes latest replayed |
	changes := self changesDuring: [
		SystemChangeFixture addSelector: #numbered withMethod: SystemChangeFixture >> #original.
		SystemChangeFixture removeSelector: #numbered.
		Smalltalk at: #SystemChangeNotifierTestScratch put: 4 ].
	self assert: 3 equals: changes size.
	self assert: (changes at: 1) seq + 1 equals: (changes at: 2) seq.
	self assert: (changes at: 2) seq + 1 equals: (changes at: 3) seq.
	latest := SystemChangeNotifier latestSeq.
	self assert: latest >= (changes at: 3) seq.
	self assert: latest equals: SystemChangeNotifier flush.
	replayed := SystemChangeNotifier changesSince: (changes at: 1) seq - 1.
	self assert: latest equals: (replayed at: 1).
	self assert: (changes collect: [ :each | each seq ]) asArray equals: (((replayed at: 2) copyFrom: 1 to: 3) collect: [ :each | each seq ]) asArray.
	self assert: #(#methodAdded #methodRemoved #globalBound) asArray equals: (((replayed at: 2) copyFrom: 1 to: 3) collect: [ :each | each kind ]) asArray
]

{ #category : #'tests - stream' }
SystemChangeNotifierTest >> testTheRingReplaysWhatItKeepsAndTellsWhatItLost [
	"The ring (ADR-035 K.3), on a notifier of the test's own with a ring of three: changesSince: answers the records after a seq it keeps, nil and how many were missed for an older one; subscribeCountingGaps:since: puts a gap mark of the missed ones and the kept records on the queue, then every later record, in one turn."
	| notifier var answer queue var items |
	notifier := SystemChangeNotifier new ringCapacity: 3.
	1 to: 5 do: [ :i | notifier changed: (SystemChange kind: #globalBound className: #SystemChangeRingProbe side: nil selector: nil epoch: i) ].
	answer := notifier changesSince: 3.
	self assert: 5 equals: (answer at: 1).
	self assert: #(4 5) asArray equals: ((answer at: 2) collect: [ :each | each seq ]) asArray.
	answer := notifier changesSince: 2.
	self assert: #(3 4 5) asArray equals: ((answer at: 2) collect: [ :each | each seq ]) asArray.
	answer := notifier changesSince: 1.
	self assert: (answer at: 2) isNil.
	self assert: 1 equals: (answer at: 3).
	self assert: #() asArray equals: ((notifier changesSince: 5) at: 2).
	queue := SharedQueue new: 8.
	self assert: 5 equals: (notifier subscribeCountingGaps: queue reference since: 0).
	items := self drain: queue.
	self assert: 2 equals: items first.
	self assert: #(3 4 5) asArray equals: ((items copyFrom: 2 to: items size) collect: [ :each | each seq ]) asArray.
	notifier changed: (SystemChange kind: #globalBound className: #SystemChangeRingProbe side: nil selector: nil epoch: 6).
	items := self drain: queue.
	self assert: #(6) asArray equals: (items collect: [ :each | each seq ]) asArray
]

{ #category : #'tests - stream' }
SystemChangeNotifierTest >> testRecordsNameTheirPackageAndTheirWriter [
	"Origins and packages (ADR-035 K.3; slice WS-MV1): a record names who made it in the change journal's words (ChangeJournal writer: during:), its session part telling a dependent's owner, and the package it concerns — an extension method's package from its category, the replaced or removed method's for a removal —, a plain method's its class's."
	| changes |
	changes := [ self changesDuring: [
		ChangeJournal writer: 'browser session 7' during: [
			SystemChangeFixture addSelector: #packaged withMethod: (Compiler compile: 'packaged ^ 1' in: SystemChangeFixture classified: #'*SUnit-probes') ].
		"A method of its own: since the review of slice WS-MV3 (M1) a workspace's evaluation does not replace or remove another writer's (testAWorkspacesEvaluationDoesNotReplaceAnotherWritersMethod)."
		ChangeJournal writer: 'evaluation in workspace w00000000000000ab' during: [
			SystemChangeFixture addSelector: #packagedToo withMethod: (Compiler compile: 'packagedToo ^ 2' in: SystemChangeFixture classified: #'*SUnit-probes') ].
		SystemChangeFixture addSelector: #plain withMethod: SystemChangeFixture >> #original.
		SystemChangeFixture removeSelector: #plain ] ]
			ensure: [
				#(#packaged #packagedToo) do: [ :each | (SystemChangeFixture includesSelector: each) ifTrue: [ SystemChangeFixture removeSelector: each ] ] ].
	self assert: 4 equals: changes size.
	self assert: #SUnit equals: (changes at: 1) package.
	self assert: 'browser session 7' equals: (changes at: 1) writer.
	self assert: 'browser session 7' equals: (changes at: 1) sessionWord.
	self assert: ((changes at: 1) isMadeBy: 'browser session 7').
	self deny: ((changes at: 1) isMadeBy: 'browser session 8').
	self assert: #SUnit equals: (changes at: 2) package.
	self assert: 'workspace w00000000000000ab' equals: (changes at: 2) sessionWord.
	self assert: ((changes at: 2) isMadeBy: 'workspace w00000000000000ab').
	self assert: #'Kernel-Tests' equals: (changes at: 3) package.
	self assert: (changes at: 3) writer isNil.
	self deny: ((changes at: 3) isMadeBy: nil)
]

{ #category : #'tests - origins' }
SystemChangeNotifierTest >> testAWorkspacesEvaluationDoesNotReplaceAnotherWritersMethod [
	"The review of slice WS-MV3, M1 (ADR-035 K.4 item 6): at the one install point (primAddSelector:withMethod:, primRemoveSelector:; D141) an evaluation in an MCP workspace is refused with CodeChangeConflict, before any effect, when the method's latest change was another writer's; the same workspace's own method, the endpoint's (mcp), a browser tab's evaluation and an unnamed writer (the build's load, a test) pass, and so does a recovery."
	[ | conflict |
	ChangeJournal writer: 'browser session 7' during: [
		SystemChangeFixture addSelector: #contested withMethod: (Compiler compile: 'contested ^ 1' in: SystemChangeFixture classified: #probes) ].
	SystemChangeNotifier flush.
	conflict := [ ChangeJournal writer: 'evaluation in workspace w00000000000000ab' during: [
			SystemChangeFixture addSelector: #contested withMethod: (Compiler compile: 'contested ^ 2' in: SystemChangeFixture classified: #probes) ].
		nil ] on: CodeChangeConflict do: [ :error | error return: error messageText ].
	self assert: (conflict includesSubstring: 'SystemChangeFixture >> contested was changed last by browser session 7').
	self assert: 1 equals: SystemChangeFixture new contested.
	self should: [ ChangeJournal writer: 'evaluation in workspace w00000000000000ab' during: [ SystemChangeFixture removeSelector: #contested ] ] raise: CodeChangeConflict.
	ChangeJournal writer: 'evaluation in browser session 8' during: [
		SystemChangeFixture addSelector: #contested withMethod: (Compiler compile: 'contested ^ 3' in: SystemChangeFixture classified: #probes) ].
	ChangeJournal writer: 'recovery' during: [
		SystemChangeFixture addSelector: #contested withMethod: (Compiler compile: 'contested ^ 4' in: SystemChangeFixture classified: #probes) ].
	self assert: 4 equals: SystemChangeFixture new contested.
	ChangeJournal writer: 'workspace w00000000000000ab' during: [
		SystemChangeFixture addSelector: #contested withMethod: (Compiler compile: 'contested ^ 5' in: SystemChangeFixture classified: #probes) ].
	SystemChangeNotifier flush.
	ChangeJournal writer: 'evaluation in workspace w00000000000000ab' during: [
		SystemChangeFixture addSelector: #contested withMethod: (Compiler compile: 'contested ^ 6' in: SystemChangeFixture classified: #probes) ].
	self assert: 6 equals: SystemChangeFixture new contested ]
		ensure: [ (SystemChangeFixture includesSelector: #contested) ifTrue: [ SystemChangeFixture removeSelector: #contested ] ]
]

{ #category : #tests }
SystemChangeNotifierTest >> testOnlyARecordOfTheNotifiersOwnIsTaken [
	"The second review of slice WS-MV3b (ADR-035 K.3): notify: takes only a SystemChange itself, of plain data, copied in the notifying process — an instance of a subclass, whose methods would run in the service's or a subscriber's process, and a record holding anything else or a kind not of the vocabulary are refused with InvalidArgument, before anything reaches the service, and are told by their class, never asked —; what the notifier publishes is a SystemChange, never a subclass's (published:package:), named after the notifying process's writer, not the one the record carries; and a record a workspace's evaluation notifies does not make it the latest writer of another writer's method — since slice WS-MV6 such a record is refused (CodeChangeConflict)."
	| subclass odd changes forged |
	subclass := Behavior primDefine: { #name -> (self freshName: 'MV3bRecord'). #superclass -> #SystemChange. #kind -> #value }.
	subclass privateSealDefined.
	subclass addSelector: #kind withMethod: (Compiler compile: 'kind ^ self error: ''a subclass''''s kind ran''' in: subclass classified: nil).
	odd := subclass kind: #methodAdded className: #SystemChangeFixture side: #instance selector: #original epoch: 0.
	self assert: (SystemChange classOf: odd) == subclass.
	self assert: nil equals: (SystemChange plainRecordOf: odd).
	self assert: (SystemChange classOf: (odd published: 1 package: nil)) == SystemChange.
	self assert: (SystemChange classOf: (odd lightened: #())) == SystemChange.
	self should: [ SystemChangeNotifier notify: odd ] raise: InvalidArgument.
	self should: [ SystemChangeNotifier notify: (SystemChange kind: #methodAdded className: 1.5 side: #instance selector: #original epoch: 0) ] raise: InvalidArgument.
	self should: [ SystemChangeNotifier notify: (SystemChange kind: #notAKind className: #SystemChangeFixture side: #instance selector: #original epoch: 0) ] raise: InvalidArgument.
	"Since slice WS-K46 a package's record is PackageManager's alone: one forged elsewhere is refused and names no package (testAPackagesNameComesFromTheManagersRecordsAlone). The forged record here binds no global and covers no advance of the epoch, under one name every seed."
	self should: [ SystemChangeNotifier notify: (SystemChange kind: #packageDefined package: (self freshName: 'MV3bForged')) ] raise: InvalidArgument.
	forged := ChangeJournal writer: 'browser session 9' during: [ SystemChange kind: #globalBound className: #SystemChangeNotifierTestForged side: nil selector: nil epoch: RuntimeDiagnostics codeModificationEpoch method: nil replacing: nil package: nil since: nil advances: 0 ].
	self assert: 'browser session 9' equals: forged writer.
	changes := self changesDuring: [ SystemChangeNotifier notify: forged ].
	self assert: 1 equals: changes size.
	self assert: (SystemChange classOf: changes first) == SystemChange.
	self assert: forged className equals: changes first className.
	self assert: ChangeJournal writer equals: changes first writer.
	[ ChangeJournal writer: 'browser session 7' during: [
		SystemChangeFixture addSelector: #claimed withMethod: (Compiler compile: 'claimed ^ 1' in: SystemChangeFixture classified: #probes) ].
	  "Since slice WS-MV6 a workspace's evaluation notifies nothing itself: only the kernel's
	  announcing methods hand over its records."
	  self
		should: [ ChangeJournal writer: 'evaluation in workspace w00000000000000ac' during: [
			SystemChangeNotifier notify: (SystemChange installed: SystemChangeFixture >> #claimed in: SystemChangeFixture selector: #claimed replacing: SystemChangeFixture >> #claimed since: RuntimeDiagnostics codeModificationEpoch) ] ]
		raise: CodeChangeConflict.
	  SystemChangeNotifier flush.
	  self assert: 'browser session 7' equals: (SystemChangeNotifier lastWriterOf: #SystemChangeFixture side: #instance selector: #claimed) ]
		ensure: [ (SystemChangeFixture includesSelector: #claimed) ifTrue: [ SystemChangeFixture removeSelector: #claimed ] ]
]

{ #category : #tests }
SystemChangeNotifierTest >> testAPackagesNameComesFromTheManagersRecordsAlone [
	"Slice WS-K46 (WS-SL1c's finding: a test that forged a #packageDefined under a fresh name each seed made the registry keep every name, and every extension category's lookup walked them all, a soak slower seed by seed): notify: takes a record of a package kind — #packageDefined, #packageChanged, #packageRemoved — from PackageManager's own turn alone, so that the registry (CodeRegistry >> notePackagesOf:) names the packages the manager holds and no other. A forged definition is refused with InvalidArgument, and a method filed under its name's extension category belongs to its class's package; a forged removal or change of a real package is refused too, the package still known. A real definition through the manager names its package for such a method, and a real removal names it no more."
	| forged real var changes |
	forged := self freshName: 'K46Forged'.
	real := self freshName: 'K46Real'.
	self should: [ SystemChangeNotifier notify: (SystemChange kind: #packageDefined package: forged) ] raise: InvalidArgument.
	self should: [ SystemChangeNotifier notify: (SystemChange kind: #packageRemoved package: #SUnit) ] raise: InvalidArgument.
	self should: [ SystemChangeNotifier notify: (SystemChange kind: #packageChanged package: #SUnit) ] raise: InvalidArgument.
	[ changes := self changesDuring: [
		SystemChangeFixture addSelector: #k46Packaged withMethod: (Compiler compile: 'k46Packaged ^ 1' in: SystemChangeFixture classified: ('*' , forged , '-probes') asSymbol).
		SystemChangeFixture addSelector: #k46Packaged withMethod: (Compiler compile: 'k46Packaged ^ 2' in: SystemChangeFixture classified: #'*SUnit-probes') ].
	self assert: #(#'Kernel-Tests' #SUnit) asArray equals: (changes collect: [ :each | each package ]) asArray.
	PackageManager apply: (PackageDefinition name: real requires: #() comment: nil).
	changes := self changesDuring: [
		SystemChangeFixture addSelector: #k46Packaged withMethod: (Compiler compile: 'k46Packaged ^ 3' in: SystemChangeFixture classified: ('*' , real , '-probes') asSymbol) ].
	self assert: { real } equals: (changes collect: [ :each | each package ]) asArray.
	"A package goes once it has no method left on another one's class."
	SystemChangeFixture removeSelector: #k46Packaged.
	PackageManager apply: (PackageRemoval name: real).
	changes := self changesDuring: [
		SystemChangeFixture addSelector: #k46Packaged withMethod: (Compiler compile: 'k46Packaged ^ 4' in: SystemChangeFixture classified: ('*' , real) asSymbol) ].
	self assert: #(#'Kernel-Tests') asArray equals: (changes collect: [ :each | each package ]) asArray ]
		ensure: [
			(SystemChangeFixture includesSelector: #k46Packaged) ifTrue: [ SystemChangeFixture removeSelector: #k46Packaged ].
			PackageManager apply: (PackageRemoval name: real) ifRefused: [ :refusal | nil ] ]
]

{ #category : #'tests - plain data' }
SystemChangeNotifierTest >> testAnEvaluationClaimsNoImageCodeByARecord [
	"Slice WS-MV6, group 1 (the re-check of D143, phases J and K): a workspace's evaluation hands notify: no record of its own — a plain #methodChanged of an image method, the route that made it the method's latest writer — (CodeChangeConflict), and the method stays the image's own; in the service's turn a workspace's evaluation's record of a change the install point refuses for the image's code takes no empty entry of it (remember:at:kind:), while a method it adds is its own; the application's packages are named once in a run of the image, a later naming refused; restoreWriters: names no writer of the image's code. The control: a record of the kernel's announcing methods is taken."
	| var plain key added |
	self
		should: [ ChangeJournal writer: 'evaluation in workspace w00000000000000mv' during: [
			SystemChangeNotifier notify: (SystemChange kind: #methodChanged className: #SystemChangeNotifier side: #instance selector: #changed: epoch: RuntimeDiagnostics codeModificationEpoch) ] ]
		raise: CodeChangeConflict.
	SystemChangeNotifier flush.
	self assert: (SystemChangeNotifier lastWriterOf: #SystemChangeNotifier side: #instance selector: #changed:) isNil.
	self assert: (SystemChangeNotifier isImageMethod: #SystemChangeNotifier side: #instance selector: #changed:).
	self deny: (SystemChangeNotifier isAnnouncingCaller: thisContext).
	self deny: (SystemChangeNotifier isAnnouncingCaller: nil).
	self assert: (SystemChangeNotifier announcingMethods allSatisfy: [ :pair | | class |
		class := (pair at: 1) isSymbol ifTrue: [ Smalltalk at: (pair at: 1) ifAbsent: [ nil ] ] ifFalse: [ pair at: 1 ].
		class isNil or: [ class includesSelector: (pair at: 2) ] ]).
	plain := SystemChangeNotifier new.
	key := { #SystemChangeNotifier. #instance. #changed: }.
	plain remember: 'evaluation in workspace w00000000000000mv' at: key kind: #methodChanged.
	self assert: (plain lastWriterOf: #SystemChangeNotifier side: #instance selector: #changed:) isNil.
	self assert: (plain isImageMethod: #SystemChangeNotifier side: #instance selector: #changed:).
	plain remember: 'evaluation in workspace w00000000000000mv' at: { #SystemChangeNotifier. nil. nil } kind: #classChanged.
	self assert: (plain isImageName: #SystemChangeNotifier).
	"The review's M1: no kind claims what exists — a #classDefined of the image's class (as
	PackageManager >> publishClass:of:… announces it), a #methodAdded of its method sent to the
	service directly."
	plain remember: 'evaluation in workspace w00000000000000mv' at: { #SystemChangeNotifier. nil. nil } kind: #classDefined.
	self assert: (plain isImageName: #SystemChangeNotifier).
	self assert: (plain isImageMethod: #SystemChangeNotifier side: #instance selector: #changed:).
	plain remember: 'evaluation in workspace w00000000000000mv' at: key kind: #methodAdded.
	self assert: (plain lastWriterOf: #SystemChangeNotifier side: #instance selector: #changed:) isNil.
	plain changed: (ChangeJournal writer: 'evaluation in workspace w00000000000000mv' during: [ SystemChange kind: #methodAdded className: #SystemChangeNotifier side: #instance selector: #changed: epoch: RuntimeDiagnostics codeModificationEpoch ]).
	self assert: (plain isImageMethod: #SystemChangeNotifier side: #instance selector: #changed:).
	"What the install point found absent is the evaluation's once its record comes."
	self deny: (plain isImageMethod: #SystemChangeNotifier side: #instance selector: #mv6Absent).
	self assert: (plain takeAbsent: { #SystemChangeNotifier. #instance. #mv6Absent }).
	self deny: (plain takeAbsent: { #SystemChangeNotifier. #instance. #mv6Absent }).
	added := { #SystemChangeNotifier. #instance. #mv6Added }.
	plain remember: 'evaluation in workspace w00000000000000mv' at: added kind: #methodAdded.
	self assert: 'evaluation in workspace w00000000000000mv' equals: (plain lastWriterOf: #SystemChangeNotifier side: #instance selector: #mv6Added).
	self assert: true equals: (plain applicationPackages: #(#'Kernel-Tests') asReadOnlyCopy).
	self assert: false equals: (plain applicationPackages: #(#System) asReadOnlyCopy).
	self assert: (plain isImageName: #SystemChangeNotifier).
	plain := SystemChangeNotifier new.
	self assert: true equals: (plain restoreWriters: { { #(#SystemChangeNotifier #instance #changed:). 'workspace w00000000000000mv' } asReadOnlyCopy. { #(#MV6NoSuchClass #instance #foo). 'workspace w00000000000000mv' } asReadOnlyCopy } asReadOnlyCopy).
	self assert: (plain lastWriterOf: #SystemChangeNotifier side: #instance selector: #changed:) isNil.
	self assert: 'workspace w00000000000000mv' equals: (plain lastWriterOf: #MV6NoSuchClass side: #instance selector: #foo).
	"The class side: the first naming of this run stands (none of the tests' names one), a second is refused."
	[ SystemChangeNotifier applicationPackages: nil ] on: CodeChangeConflict do: [ :error | error return: nil ].
	self should: [ SystemChangeNotifier applicationPackages: #(#System) ] raise: CodeChangeConflict.
	self assert: (SystemChangeNotifier isImageName: #SystemChangeNotifier)
]

{ #category : #tests }
SystemChangeNotifierTest >> testAClassesChangeWithItsMethodsIsOneRecord [
	"ADR-035 K.2, K.3: a change of a class in place that brings methods is one record. Whoever listens to one of the methods is
	told of it, as of a save of its own, and whoever listens to the class is told of the class, each once; also where the change came between the reading and the
	registration. The sender is the last writer of what it typed, and not of a method that only got a variable's new name."
	| package name below header var queues var listen var heard var seq |
	package := ('NotifyAlong', SystemChangeNotifier latestSeq printString, 'x', self identityHash printString) asSymbol.
	name := (package, 'Class') asSymbol.
	below := (package, 'Below') asSymbol.
	header := [ :class :above :variables | 'Class { #name : #', class, ', #superclass : #', above, ', #instVars : [ ', variables, ' ], #category : ''', package, ''' }' ].
	[ PackageManager apply: (PackageDefinition name: package requires: #(#'Kernel-Objects') comment: 'A test''s.').
	PackageManager apply: (ClassSave package: package definition: (header value: name value: #IdentityObject value: '''old''') comment: nil newVersion: false methods: {
		{ #instance. 'typed ^ 1'. nil }. { #instance. 'renamed ^ old'. nil } }).
	PackageManager apply: (ClassSave package: package definition: (header value: below value: name value: '') comment: nil newVersion: false methods: { { #instance. 'under ^ old'. nil }. { #instance. 'other ^ 1'. nil } }).
	SystemChangeNotifier flush.
	seq := SystemChangeNotifier latestSeq.
	queues := OrderedCollection new.
	listen := [ :aspects :aBase | | queue |
		queue := SharedQueue new: 32.
		queues add: queue.
		aspects do: [ :each | SystemChangeNotifier register: each for: (CodeDependent tab: 700 + queues size notifying: queue reference) base: aBase implicit: false ].
		queue ].
	heard := [ :queue | | found |
		found := OrderedCollection new.
		[ queue isEmpty ] whileFalse: [ | item | item := queue next. found add: { (item at: 2) kind. (item at: 2) selector. (item at: 2) seq - seq } ].
		found asArray ].
	listen value: { CodeAspect definitionOf: name. CodeAspect method: #typed class: name side: #instance } value: nil.
	listen value: { CodeAspect method: #under class: below side: #instance } value: nil.
	listen value: { CodeAspect wholePackage: package } value: nil.
	listen value: { CodeAspect method: #other class: below side: #instance } value: nil.
	PackageManager
		apply: (ClassUpdate className: name definition: (header value: name value: #IdentityObject value: '''new''') comment: nil methods: { { #instance. 'typed ^ 2'. nil } } renamed: { #old -> #new })
		origin: nil writer: 'workspace w1' filesFollow: false expecting: nil ifRefused: [ :refusal | self fail: refusal text ].
	self assert: seq + 1 equals: SystemChangeNotifier flush.
	self assert: { { #classChanged. nil. 1 }. { #methodChanged. #typed. 1 } } equals: (heard value: (queues at: 1)).
	self assert: { { #methodChanged. #under. 1 } } equals: (heard value: (queues at: 2)).
	self assert: { { #classChanged. nil. 1 } } equals: (heard value: (queues at: 3)).
	self assert: #() asArray equals: (heard value: (queues at: 4)).
	listen value: { CodeAspect method: #renamed class: name side: #instance } value: seq.
	SystemChangeNotifier flush.
	self assert: { { #methodChanged. #renamed. 1 } } equals: (heard value: (queues at: 5)).
	self assert: #('workspace w1' 'evaluation' 'evaluation') asArray equals: {
		SystemChangeNotifier lastWriterOf: name side: #instance selector: #typed.
		SystemChangeNotifier lastWriterOf: name side: #instance selector: #renamed.
		SystemChangeNotifier lastWriterOf: below side: #instance selector: #under } ]
		ensure: [
			{ below. name } do: [ :each | PackageManager apply: (ClassRemoval className: each) ifRefused: [ :refusal | nil ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
]

{ #category : #tests }
SystemChangeNotifierTest >> testChangesWithTheSameContentAreEqual [
	"ADR-014 §5: a change is a value. One that brought no methods says nothing of any, whether its maker named none or wasn't asked, so two of the same content are equal."
	| one other |
	one := SystemChange kind: #classChanged className: #SystemChangeNotifierTest side: nil selector: nil epoch: 7.
	other := (SystemChange kind: #classChanged className: #SystemChangeNotifierTest side: nil selector: nil epoch: 7) withNewMethods: #().
	self assert: one equals: other.
	self assert: one hash equals: other hash.
	self assert: 0 equals: other newMethods size.
	self deny: one = (one withNewMethods: #(#(#instance #one)))
]

{ #category : #'tests - plain data' }
SystemChangeNotifierTest >> testWhatNobodyTypedKeepsItsWriter [
	"§28.3, D274, ADR-035 K.4 item 6: a method that the system wrote anew for a variable's new name
	(SystemChange >> asRewritten) and one that a recovery installs again stay the one's who wrote them, though their
	epoch goes on; the image's own methods stay its own where only the header of their class changes, and not
	where another class has the name. The mark goes with the record as plain data."
	| plain record |
	plain := SystemChangeNotifier new.
	record := [ :kind :writer :selector | ChangeJournal writer: writer during: [
		SystemChange kind: kind className: #SystemChangeNotifier side: (selector isNil ifTrue: [ nil ] ifFalse: [ #instance ]) selector: selector epoch: RuntimeDiagnostics codeModificationEpoch ] ].
	plain changed: (record value: #methodChanged value: 'browser session 99' value: #typed).
	self deny: (record value: #methodChanged value: 'workspace w1' value: #typed) isRewritten.
	self assert: (SystemChange plainRecordOf: (record value: #methodChanged value: 'workspace w1' value: #typed) asRewritten) isRewritten.
	plain changed: (record value: #methodChanged value: 'workspace w1' value: #typed) asRewritten.
	self assert: 'browser session 99' equals: (plain lastWriterOf: #SystemChangeNotifier side: #instance selector: #typed).
	self assert: plain ring last writer equals: 'workspace w1'.
	plain changed: (ChangeJournal origin: 'recovery' during: [ record value: #methodChanged value: nil value: #typed ]).
	self assert: 'browser session 99' equals: (plain lastWriterOf: #SystemChangeNotifier side: #instance selector: #typed).
	plain changed: (record value: #methodChanged value: 'workspace w1' value: #typed).
	self assert: 'workspace w1' equals: (plain lastWriterOf: #SystemChangeNotifier side: #instance selector: #typed).
	plain changed: (record value: #methodChanged value: 'workspace w1' value: #changed:) asRewritten.
	plain changed: (record value: #classChanged value: 'workspace w1' value: nil).
	self assert: { false. true } equals: { plain isImageName: #SystemChangeNotifier. plain isImageMethod: #SystemChangeNotifier side: #instance selector: #changed: }.
	plain changed: (record value: #classVersioned value: 'workspace w1' value: nil).
	self deny: (plain isImageMethod: #SystemChangeNotifier side: #instance selector: #changed:)
]

{ #category : #'tests - plain data' }
SystemChangeNotifierTest >> testTheServiceTakesItsProtocolAndPlainDataAlone [
	"Slice WS-MV6, groups 2 and 3: the service's reference is a class variable any evaluation reads (classVarNamed: 'Service'); a turn of anything outside the class side's protocol — a private method that writes the writers' table, instVarAt:put:, perform:with: — fails before it runs (ActorMessage >> runOn:, acceptsActorMessage:), and a request's argument of a program's own class runs none of its methods in the service's turn, told by class and refused; the class side's own requests go on (the control)."
	| service odd |
	service := SystemChangeNotifier classVarNamed: 'Service'.
	self assert: service == SystemChangeNotifier service.
	self should: [ (service request: #remember:at: with: 'workspace w00000000000000mv' with: #(#SystemChangeNotifier #instance #changed:) asReadOnlyCopy) value ] raise: Error.
	self should: [ (service request: #instVarAt: with: 1) value ] raise: Error.
	self should: [ (service request: #perform:with: with: #isImageName: with: #SystemChangeNotifier) value ] raise: Error.
	self should: [ (service request: #initialize) value ] raise: Error.
	self assert: (SystemChangeNotifier lastWriterOf: #SystemChangeNotifier side: #instance selector: #changed:) isNil.
	odd := Behavior primDefine: { #name -> (self freshName: 'MV6Odd'). #superclass -> #ValueObject. #kind -> #value }.
	odd privateSealDefined.
	"Each method fails where it runs: run in the service's turn, it would fail the request."
	#('isInteger' 'isKindOf: aClass' 'asSymbol' 'isReadWrite' 'size' 'isNil' 'notNil') do: [ :pattern |
		odd addSelector: (Parser parseMethod: pattern, ' ^ 1') selector withMethod: (Compiler compile: pattern, ' ^ self error: ''ran in the service''' in: odd classified: #probes) ].
	self assert: ((service request: #changesSince: with: odd basicNew complete) value isKindOf: Array).
	self assert: false equals: (service request: #isImageName: with: odd basicNew complete) value.
	self assert: nil equals: (service request: #lastWriterOf:side:selector: withArguments: { odd basicNew complete. #instance. #changed: }) value.
	self assert: #() asArray equals: (service request: #aspectsWithOwnersBeginning: with: odd basicNew complete) value.
	self assert: false equals: (service request: #isSameWriter:as: with: odd basicNew complete with: 'workspace w1') value.
	self deny: (ServiceSubscribers isSubscriber: odd basicNew complete).
	"The control: the class side's requests."
	self assert: SystemChangeNotifier latestSeq isInteger.
	self assert: (SystemChangeNotifier isImageName: #SystemChangeNotifier)
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testThePrimitivesOwnSelectorsAnnounce [
	"Every code change announces itself (ADR-035 K.2, J.9's boundary moved; slice WS-MV1): primAddSelector:withMethod: (#methodAdded, then #methodChanged naming what the method it replaced was — its source, never the method), primRemoveSelector: (#methodRemoved naming what the removed method was), Smalltalk primAt:put: (#globalBound), Behavior primDefine: (#classDeclared, the class unbound), primUpdate: (#classChanged), primBind (#classDefined), ValueClass primNamed:... (#classDeclared) and Smalltalk primRemoveKey: (#classRemoved for a class) — each with the epoch before it and one advance."
	| name valueName var class changes |
	name := self freshName: 'MV1Announced'.
	valueName := self freshName: 'MV1AnnouncedValue'.
	changes := self changesDuring: [
		SystemChangeFixture primAddSelector: #primAnnounced withMethod: SystemChangeFixture >> #original.
		SystemChangeFixture primAddSelector: #primAnnounced withMethod: SystemChangeFixture >> #alternative.
		SystemChangeFixture primRemoveSelector: #primAnnounced.
		Smalltalk primAt: #SystemChangeNotifierTestScratch put: 5.
		class := Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests' }.
		class privateSealDefined.
		class primUpdate: { #comment -> 'announced' }.
		class primBind.
		ValueClass primNamed: valueName fields: #(#x) equalityKey: #(#x) constraints: nil.
		Smalltalk primRemoveKey: name ].
	self assert: #(#methodAdded #methodChanged #methodRemoved #globalBound #classDeclared #classChanged #classDefined #classDeclared #classRemoved) asArray equals: (changes collect: [ :each | each kind ]) asArray.
	self assert: (SystemChangeFixture >> #original) == (changes at: 1) method.
	self deny: (changes at: 1) hasPrevious.
	self assert: (SystemChangeFixture >> #original) sourceCode equals: (changes at: 2) previousSourceText.
	self assert: (SystemChangeFixture >> #alternative) sourceCode equals: (changes at: 3) previousSourceText.
	self assert: (changes at: 3) hasPrevious.
	self assert: name equals: (changes at: 5) className.
	self assert: #'Kernel-Tests' equals: (changes at: 5) package.
	self assert: valueName equals: (changes at: 8) className.
	self assert: name equals: (changes at: 9) className.
	self assert: (changes allSatisfy: [ :each | each advances = 1 and: [ each since notNil and: [ each since < each epoch ] ] ]).
	self deny: (SystemChangeFixture includesSelector: #primAnnounced)
]

{ #category : #support }
SystemChangeNotifierTest >> sneakInstall: aSelector [
	"Install SystemChangeFixture >> #original under aSelector with no record: through a primitive method a program compiled under a name of its own, sneakInstall:with: on the fixture's class side — the residue the backstop is for (the review of slice WS-MV1, M1: the private methods announce when a program sends them). The helper's own installation is announced."
	(SystemChangeFixture class includesSelector: #sneakInstall:with:) ifFalse: [
		SystemChangeFixture class
			addSelector: #sneakInstall:with:
			withMethod: (Compiler compile: 'sneakInstall: aSelector with: aMethod <primitive: #behaviorInstallMethod> ^ nil' in: SystemChangeFixture class classified: #probes) ].
	SystemChangeFixture sneakInstall: aSelector with: SystemChangeFixture >> #original
]

{ #category : #support }
SystemChangeNotifierTest >> removeSneak [
	(SystemChangeFixture class includesSelector: #sneakInstall:with:) ifTrue: [ SystemChangeFixture class removeSelector: #sneakInstall:with: ].
	(SystemChangeFixture includesSelector: #unannounced) ifTrue: [ SystemChangeFixture removeSelector: #unannounced ]
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testAChangeNoRecordAnnouncesIsAGapAtTheFirstFlush [
	"The backstop (ADR-035 K.2; the review of slice WS-MV1, M1): a primitive method a program compiled under its own name announces nothing, and the notifier counts the epoch's advances against what its records cover — the first flush that sees the shortfall publishes it as a gap: a gap mark on a counting queue, no record."
	| queue var items |
	queue := SharedQueue new: 32.
	SystemChangeNotifier subscribeCountingGaps: queue reference.
	[ self sneakInstall: #unannounced.
	  SystemChangeNotifier flush.
	  self drain: queue.
	  self sneakInstall: #unannounced.
	  SystemChangeNotifier flush.
	  items := self drain: queue.
	  self assert: #(1) asArray equals: items asArray ]
		ensure: [
			SystemChangeNotifier unsubscribe: queue reference.
			self removeSneak.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testAFlushInsideAChangeTellsNoGap [
	"A flush while PackageManager's class sequence is half made, its advances there and its one record not, which the class's initialize holds there: no gap, then or later, and the record when it comes. A silent change beside it is a gap at the first flush after it."
	| queue begun goes name package var items |
	queue := SharedQueue new: 32.
	begun := SharedQueue new: 1.
	goes := SharedQueue new: 1.
	name := self freshName: 'HalfMade'.
	package := self freshName: 'HalfMadeIn'.
	PackageManager apply: (PackageDefinition name: package requires: #(#'Kernel-Objects') comment: 'A test''s.').
	Smalltalk at: #HalfMadeBegun put: begun reference; at: #HalfMadeGoes put: goes reference.
	SystemChangeNotifier subscribeCountingGaps: queue reference.
	SystemChangeNotifier flush.
	self drain: queue.
	[ | task |
	  task := Task execute: [
		PackageManager apply: (ClassSave package: package definition: 'Class { #name : #', name, ', #superclass : #IdentityObject, #category : ''', package, ''' }' comment: nil newVersion: false methods: {
			{ #class. 'initialize (SharedQueue on: HalfMadeBegun) nextPut: #begun. (SharedQueue on: HalfMadeGoes) next'. nil }.
			{ #instance. 'one ^ 1'. nil } }).
		#applied ].
	  begun next.
	  SystemChangeNotifier flush.
	  SystemChangeNotifier flush.
	  self assert: (self drain: queue) isEmpty.
	  self sneakInstall: #unannounced.
	  SystemChangeNotifier flush.
	  goes nextPut: #go.
	  self assert: #applied equals: task value.
	  SystemChangeNotifier flush.
	  items := self drain: queue.
	  self assert: #(1) asArray equals: (items select: [ :each | each isInteger ]) asArray.
	  self assert: 1 equals: (items count: [ :each | (each isKindOf: SystemChange) and: [ each className == name and: [ each kind == #classDefined ] ] ]) ]
		ensure: [
			goes isEmpty ifTrue: [ goes nextPut: #go ].
			SystemChangeNotifier unsubscribe: queue reference.
			self removeSneak.
			(Smalltalk includesKey: name) ifTrue: [ PackageManager apply: (ClassRemoval className: name) ].
			PackageManager apply: (PackageRemoval name: package).
			#(#HalfMadeBegun #HalfMadeGoes) do: [ :each | Smalltalk removeKey: each ].
			SystemChangeNotifier flush ]
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testAChangeThatEndsWithoutARecordIsAGap [
	"changing:during: of a change whose record never comes: no gap while it is under way, one at the first flush after it, also where it ends by an error. Each later one is a gap too: nothing is netted away."
	| queue var items |
	queue := SharedQueue new: 32.
	self sneakInstall: #unannounced.
	SystemChangeNotifier subscribeCountingGaps: queue reference.
	SystemChangeNotifier flush.
	self drain: queue.
	[ SystemChangeNotifier changing: 1 during: [
		self sneakInstall: #unannounced.
		SystemChangeNotifier flush.
		self assert: (self drain: queue) isEmpty ].
	  SystemChangeNotifier flush.
	  self assert: #(1) asArray equals: (self drain: queue) asArray.
	  [ SystemChangeNotifier changing: 3 during: [
		self sneakInstall: #unannounced.
		self error: 'ends here' ] ] on: Error do: [ :error | error return: nil ].
	  self sneakInstall: #unannounced.
	  SystemChangeNotifier flush.
	  self assert: #(2) asArray equals: (self drain: queue) asArray ]
		ensure: [
			SystemChangeNotifier unsubscribe: queue reference.
			self removeSneak.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testAnEvaluationHidesNoSilentChange [
	"An evaluation of a workspace says of no change that it is under way, neither through changing:during: nor by a message to the service: its silent change is a gap at the flush beside it."
	| queue service |
	queue := SharedQueue new: 32.
	service := SystemChangeNotifier classVarNamed: 'Service'.
	self sneakInstall: #unannounced.
	SystemChangeNotifier subscribeCountingGaps: queue reference.
	SystemChangeNotifier flush.
	self drain: queue.
	[ ChangeJournal writer: 'evaluation in workspace w00000000000000mv' during: [
		SystemChangeNotifier changing: 5 during: [
			service send: #underWay: with: 5.
			self sneakInstall: #unannounced.
			SystemChangeNotifier flush ] ].
	  self assert: #(1) asArray equals: (self drain: queue) asArray ]
		ensure: [
			SystemChangeNotifier unsubscribe: queue reference.
			self removeSneak.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testALateRecordDoesNotHideALaterSilentChange [
	"The re-check of slice WS-MV1's review: a flush inside a class sequence — three advances made, their one record still on its way, here on a notifier of the test's own — tells nothing of them, and once the record is there, a later change no record announces is a gap at the gate's next flush."
	| var notifier var queue var before |
	self sneakInstall: #unannounced.
	[ notifier := SystemChangeNotifier new.
	  queue := SharedQueue new: 16.
	  notifier subscribeCountingGaps: queue reference.
	  before := RuntimeDiagnostics codeModificationEpoch.
	  notifier underWay: 3.
	  self sneakInstall: #unannounced.
	  self sneakInstall: #unannounced.
	  self sneakInstall: #unannounced.
	  notifier flush.
	  self assert: (self drain: queue) isEmpty.
	  notifier changed: (SystemChange kind: #classDefined className: #SystemChangeFixture side: nil selector: nil epoch: RuntimeDiagnostics codeModificationEpoch method: nil replacing: nil package: nil since: before advances: 3).
	  notifier underWay: -3.
	  self drain: queue.
	  self sneakInstall: #unannounced.
	  notifier flush.
	  self assert: #(1) asArray equals: (self drain: queue) asArray ]
		ensure: [
			self removeSneak.
			SystemChangeNotifier flush ]
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testAClassMerelyNamedBehaviorIsNotExempt [
	"The re-check of slice WS-MV1's review: the primitives' exemption compares the sender's class with the kernel's own classes by identity (their class indices), so a method of a class defined at run time under the name Behavior that sends a private method does not change code silently: the change is refused (or announced), never made unannounced."
	| fake queue var outcome var items |
	fake := Behavior primDefine: { #name -> #Behavior. #superclass -> #IdentityObject. #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests' }.
	fake addSelector: #sneak:with: withMethod: (Compiler compile: 'sneak: aSelector with: aMethod ^ SystemChangeFixture privateAddSelector: aSelector withMethod: aMethod' in: fake classified: #probes).
	queue := SharedQueue new: 16.
	SystemChangeNotifier subscribeCountingGaps: queue reference.
	[ SystemChangeNotifier flush.
	  self drain: queue.
	  outcome := [ fake basicNew sneak: #namedBehavior with: SystemChangeFixture >> #original. #done ] on: Error do: [ :error | error return: #refused ].
	  SystemChangeNotifier flush.
	  items := self drain: queue.
	  self assert: ((outcome == #refused and: [ (SystemChangeFixture includesSelector: #namedBehavior) not ])
		or: [ items anySatisfy: [ :each | (each isKindOf: SystemChange) and: [ each selector == #namedBehavior ] ] ]).
	  self deny: (items anySatisfy: [ :each | each isInteger ]) ]
		ensure: [
			SystemChangeNotifier unsubscribe: queue reference.
			(SystemChangeFixture includesSelector: #namedBehavior) ifTrue: [ SystemChangeFixture removeSelector: #namedBehavior ].
			SystemChangeNotifier flush ]
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testAProgramsPrivateSendIsAnnounced [
	"The review of slice WS-MV1, M1: the private primitive methods change code unannounced only inside the build's load step or for the code-modifying classes' methods (Behavior isCodeModifyingCaller:, mt_interp's code_change_permitted); a program's own send — this test's — is announced as the primitive's own selector announces it."
	| name changes |
	name := self freshName: 'MV1Private'.
	changes := self changesDuring: [
		SystemChangeFixture privateAddSelector: #privatelySent withMethod: SystemChangeFixture >> #original.
		SystemChangeFixture privateRemoveSelector: #privatelySent.
		Smalltalk privateAt: #SystemChangeNotifierTestScratch put: 6.
		Behavior privateDefine: { #name -> name. #superclass -> #IdentityObject. #category -> #'Kernel-Tests'. #package -> #'Kernel-Tests' } ].
	self assert: #(#methodAdded #methodRemoved #globalBound #classDeclared) asArray equals: (changes collect: [ :each | each kind ]) asArray.
	self assert: (changes allSatisfy: [ :each | each advances = 1 ]).
	self deny: (Behavior isCodeModifyingCaller: thisContext).
	self deny: (SystemChangeFixture includesSelector: #privatelySent)
]

{ #category : #'tests - stream' }
SystemChangeNotifierTest >> testAFullCountingQueueIsMarkedAtOnce [
	"The review of slice WS-MV1, m1: a counting queue keeps its last place for a gap mark, so five records into a queue of three leave two records and a gap mark on it with no flush; what it missed after the mark is told at the next flush."
	| notifier queue items |
	notifier := SystemChangeNotifier new.
	queue := SharedQueue new: 3.
	notifier subscribeCountingGaps: queue reference.
	1 to: 5 do: [ :i | notifier changed: (SystemChange kind: #globalBound className: #SystemChangeRingProbe side: nil selector: nil epoch: i) ].
	items := self drain: queue.
	self assert: 3 equals: items size.
	self assert: #(1 2) asArray equals: ((items copyFrom: 1 to: 2) collect: [ :each | each seq ]) asArray.
	self assert: 1 equals: items last.
	notifier flush.
	self assert: #(2) asArray equals: (self drain: queue) asArray
]

{ #category : #'tests - stream' }
SystemChangeNotifierTest >> testTheStreamHasALifeAndRecordsTheirTime [
	"The review of slice WS-MV1: n3, the stream's life — the run it belongs to, the same through the run —, which a since must come with: a since of another life replays the ring after a gap mark; and m3, a record's time, the wall clock's when it was made, no part of its equality."
	| notifier queue life items first other |
	notifier := SystemChangeNotifier new.
	notifier changed: (SystemChange kind: #globalBound className: #SystemChangeRingProbe side: nil selector: nil epoch: 1).
	life := notifier life.
	self assert: life isInteger.
	queue := SharedQueue new: 8.
	self assert: { 1. life } equals: (notifier subscribeCountingGaps: queue reference since: 1 life: life) asArray.
	self assert: #() asArray equals: (self drain: queue) asArray.
	notifier unsubscribe: queue reference.
	self assert: life equals: notifier life.
	notifier subscribeCountingGaps: queue reference since: 1 life: life - 1.
	items := self drain: queue.
	self assert: 1 equals: items first.
	self assert: #(1) asArray equals: ((items copyFrom: 2 to: items size) collect: [ :each | each seq ]) asArray.
	first := SystemChange kind: #globalBound className: #SystemChangeRingProbe side: nil selector: nil epoch: 1.
	self assert: first time isInteger.
	other := SystemChange kind: #globalBound className: #SystemChangeRingProbe side: nil selector: nil epoch: 1.
	self assert: first equals: other
]

{ #category : #'tests - stream' }
SystemChangeNotifierTest >> testTheStreamHoldsNoCodeObject [
	"The batch check of slice WS-MV1 (stage C's re-form, ADR-033): a record holds what a replaced or removed method was — its source, a fresh String, its category, the names its literals held —, never the method; the records the notifier keeps (its ring) and a dependent's notices are light, holding no installed method either, their source a copy (a value's == is its representation's, so the test reads the copies' texts, not their identity); a subscriber's record keeps the installed method (the journal's #installed takes its source from it)."
	| changes replayed light |
	changes := self changesDuring: [
		SystemChangeFixture addSelector: #lightProbe withMethod: SystemChangeFixture >> #original.
		SystemChangeFixture addSelector: #lightProbe withMethod: SystemChangeFixture >> #alternative.
		SystemChangeFixture removeSelector: #lightProbe ].
	self assert: (SystemChangeFixture >> #alternative) == (changes at: 2) method.
	self assert: (SystemChangeFixture >> #original) sourceCode equals: (changes at: 2) previousSourceText.
	self assert: #(#original) asArray equals: ((changes at: 2) previousNames at: 1) asArray.
	replayed := ((SystemChangeNotifier changesSince: (changes at: 1) seq - 1) at: 2) select: [ :each | each selector == #lightProbe ].
	self assert: 3 equals: replayed size.
	self assert: (replayed allSatisfy: [ :each | each isLight and: [ each method isNil ] ]).
	light := replayed at: 2.
	self assert: (SystemChangeFixture >> #alternative) sourceCode equals: light sourceText.
	self assert: (light touched includes: (CodeAspect method: #lightProbe class: #SystemChangeFixture side: #instance))
]

{ #category : #tests }
SystemChangeNotifierTest >> testTheWriterIsTheClaudeCodeSessionAndEveryTabIsOne [
	"The administrator's decision D144 (slice WS-MV7): the conflict check compares writers (SystemChange class >> writerNameOf:clients:) — every MCP workspace of one Claude Code session one writer, its session named by client:ofWorkspace:, the first naming standing (a session id, a UUID, since slice WS-MV8: another client is a writer name, D146); every browser tab one writer, the browser —: an evaluation in workspace 2 of session S replaces the method workspace 1 of S changed last; one in a workspace of another session, or of one that named no session, is refused; a tab stays another writer to a workspace; and a workspace's evaluation may not name a workspace's session."
	| one two other plain |
	one := 'w00000000007a0001'.
	two := 'w00000000007a0002'.
	other := 'w00000000007a0003'.
	plain := 'w00000000007a0004'.
	SystemChangeNotifier client: '7a000000-0000-4000-8000-000000000001' ofWorkspace: one.
	SystemChangeNotifier client: '7a000000-0000-4000-8000-000000000001' ofWorkspace: two.
	SystemChangeNotifier client: '7a000000-0000-4000-8000-000000000002' ofWorkspace: other.
	SystemChangeNotifier client: nil ofWorkspace: plain.
	SystemChangeNotifier client: '7a000000-0000-4000-8000-000000000001' ofWorkspace: plain.
	self assert: 'Claude Code session 7a000000-0000-4000-8000-000000000001' equals: (SystemChangeNotifier writerNameOf: 'evaluation in workspace ', two).
	self assert: 'workspace ', plain equals: (SystemChangeNotifier writerNameOf: 'workspace ', plain).
	self assert: 'browser' equals: (SystemChangeNotifier writerNameOf: 'browser session 3').
	self assert: 'browser' equals: (SystemChange writerNameOf: 'evaluation in browser session 8' clients: nil).
	self assert: nil equals: (SystemChange writerNameOf: 'recovery' clients: nil).
	self deny: (SystemChangeNotifier isAnotherWriter: 'workspace ', one than: 'workspace ', two).
	self assert: (SystemChangeNotifier isAnotherWriter: 'workspace ', one than: 'workspace ', other).
	self assert: (SystemChangeNotifier isAnotherWriter: 'workspace ', one than: 'workspace ', plain).
	self deny: (SystemChangeNotifier isAnotherWriter: 'browser session 3' than: 'browser session 5').
	self assert: (SystemChangeNotifier isAnotherWriter: 'evaluation in browser session 3' than: 'workspace ', two).
	[ ChangeJournal writer: 'workspace ', one during: [
		SystemChangeFixture addSelector: #oneWriter withMethod: (Compiler compile: 'oneWriter ^ 1' in: SystemChangeFixture classified: #probes) ].
	SystemChangeNotifier flush.
	ChangeJournal writer: 'evaluation in workspace ', two during: [
		SystemChangeFixture addSelector: #oneWriter withMethod: (Compiler compile: 'oneWriter ^ 2' in: SystemChangeFixture classified: #probes) ].
	self assert: 2 equals: SystemChangeFixture new oneWriter.
	SystemChangeNotifier flush.
	{ other. plain } do: [ :each | | conflict |
		conflict := [ ChangeJournal writer: 'evaluation in workspace ', each during: [
				SystemChangeFixture addSelector: #oneWriter withMethod: (Compiler compile: 'oneWriter ^ 3' in: SystemChangeFixture classified: #probes) ].
			nil ] on: CodeChangeConflict do: [ :error | error return: error messageText ].
		self assert: (conflict includesSubstring: 'was changed last by evaluation in workspace ', two) ].
	self assert: 2 equals: SystemChangeFixture new oneWriter.
	ChangeJournal writer: 'browser session 3' during: [
		SystemChangeFixture addSelector: #oneWriter withMethod: (Compiler compile: 'oneWriter ^ 4' in: SystemChangeFixture classified: #probes) ].
	SystemChangeNotifier flush.
	self should: [ ChangeJournal writer: 'evaluation in workspace ', two during: [
			SystemChangeFixture addSelector: #oneWriter withMethod: (Compiler compile: 'oneWriter ^ 5' in: SystemChangeFixture classified: #probes) ] ] raise: CodeChangeConflict.
	self should: [ ChangeJournal writer: 'evaluation in workspace ', two during: [ SystemChangeNotifier client: '7a000000-0000-4000-8000-000000000002' ofWorkspace: 'w00000000007a0005' ] ] raise: CodeChangeConflict.
	self assert: 4 equals: SystemChangeFixture new oneWriter ]
		ensure: [ (SystemChangeFixture includesSelector: #oneWriter) ifTrue: [ SystemChangeFixture removeSelector: #oneWriter ] ]
]

{ #category : #tests }
SystemChangeNotifierTest >> testAWriterNameIsOneWriterForEverySession [
	"The administrator's decision D146 (slice WS-MV8): a client that is no Claude Code session id is the one writer name the endpoint was given for all of one's sessions (manytalk mcp --writer) — 'Claude Code' and the name, SystemChange class >> writerNameOf:clients: —: an evaluation in a workspace one session opened under the name replaces what a workspace another session opened under it changed last; one in a workspace under another name, or of a session named by its id, is refused."
	| one two other session |
	one := 'w00000000008a0001'.
	two := 'w00000000008a0002'.
	other := 'w00000000008a0003'.
	session := 'w00000000008a0004'.
	SystemChangeNotifier client: 'mv8-notifier-name' ofWorkspace: one.
	SystemChangeNotifier client: 'mv8-notifier-name' ofWorkspace: two.
	SystemChangeNotifier client: 'mv8-notifier-other' ofWorkspace: other.
	SystemChangeNotifier client: '8a000000-0000-4000-8000-000000000001' ofWorkspace: session.
	self assert: 'Claude Code mv8-notifier-name' equals: (SystemChangeNotifier writerNameOf: 'evaluation in workspace ', two).
	self assert: 'Claude Code session 8a000000-0000-4000-8000-000000000001' equals: (SystemChangeNotifier writerNameOf: 'workspace ', session).
	self assert: 'Claude Code mv8-other' equals: (SystemChange writerNameOf: 'workspace w1' clients: (Dictionary new at: 'workspace w1' put: 'mv8-other'; yourself)).
	self deny: (SystemChangeNotifier isAnotherWriter: 'workspace ', one than: 'workspace ', two).
	self assert: (SystemChangeNotifier isAnotherWriter: 'workspace ', one than: 'workspace ', other).
	self assert: (SystemChangeNotifier isAnotherWriter: 'workspace ', one than: 'workspace ', session).
	[ ChangeJournal writer: 'workspace ', one during: [
		SystemChangeFixture addSelector: #namedWriter withMethod: (Compiler compile: 'namedWriter ^ 1' in: SystemChangeFixture classified: #probes) ].
	SystemChangeNotifier flush.
	ChangeJournal writer: 'evaluation in workspace ', two during: [
		SystemChangeFixture addSelector: #namedWriter withMethod: (Compiler compile: 'namedWriter ^ 2' in: SystemChangeFixture classified: #probes) ].
	self assert: 2 equals: SystemChangeFixture new namedWriter.
	SystemChangeNotifier flush.
	{ other. session } do: [ :each |
		self should: [ ChangeJournal writer: 'evaluation in workspace ', each during: [
				SystemChangeFixture addSelector: #namedWriter withMethod: (Compiler compile: 'namedWriter ^ 3' in: SystemChangeFixture classified: #probes) ] ] raise: CodeChangeConflict ].
	self assert: 2 equals: SystemChangeFixture new namedWriter ]
		ensure: [ (SystemChangeFixture includesSelector: #namedWriter) ifTrue: [ SystemChangeFixture removeSelector: #namedWriter ] ]
]

{ #category : #tests }
SystemChangeNotifierTest >> testTheLatestWritersOfAClassAreInTheOrderOfTheirTexts [
	"A refusal names the first of another writer's (conflictOfEvaluationForName:methods:): the name's
	own, then the methods in the order of their texts, the instance side first, not in the order
	of the record's hash table (slice WS-K100). The forged records are under one name every seed."
	| selectors writers texts |
	selectors := #(#alpha #beta #delta #epsilon #eta #gamma #iota #kappa #lambda #theta #zeta).
	ChangeJournal writer: 'browser session 9' during: [
		selectors reverse do: [ :each |
			#(#class #instance) do: [ :side |
				SystemChangeNotifier notify: (SystemChange kind: #methodAdded className: #SystemChangeNotifierTestOrder side: side selector: each epoch: RuntimeDiagnostics codeModificationEpoch method: nil replacing: nil package: nil since: nil advances: 0) ] ].
		SystemChangeNotifier notify: (SystemChange kind: #globalBound className: #SystemChangeNotifierTestOrder side: nil selector: nil epoch: RuntimeDiagnostics codeModificationEpoch method: nil replacing: nil package: nil since: nil advances: 0) ].
	writers := SystemChangeNotifier lastWritersOfName: #SystemChangeNotifierTestOrder methods: true.
	texts := (writers collect: [ :each | each at: 1 ]) asArray.
	self assert: texts first equals: 'SystemChangeNotifierTestOrder'.
	self
		assert: texts
		equals: { 'SystemChangeNotifierTestOrder' }, (selectors collect: [ :each | 'SystemChangeNotifierTestOrder >> ', each asString ]), (selectors collect: [ :each | 'SystemChangeNotifierTestOrder class >> ', each asString ])
]

{ #category : #'tests - primitives' }
SystemChangeNotifierTest >> testAChangeCancelledAnywhereIsUnderWayNoMore [
	"changing:during: cancelled at any moment, between its word to the service and the next step too: what it said it takes back. Otherwise one silent change after it would be told to nobody. Each task here has done one turn of its loop more than the last when its first quantum ends."
	| queue |
	queue := SharedQueue new: 32.
	self sneakInstall: #unannounced.
	SystemChangeNotifier subscribeCountingGaps: queue reference.
	SystemChangeNotifier flush.
	self drain: queue.
	[ 1 to: 400 do: [ :turns | | task |
		task := Task execute: [
			turns timesRepeat: [ nil ].
			[ true ] whileTrue: [ SystemChangeNotifier changing: 1 during: [ nil ] ] ].
		Processor yield.
		task cancel.
		task awaitOutcome ].
	  self sneakInstall: #unannounced.
	  SystemChangeNotifier flush.
	  self assert: #(1) asArray equals: (self drain: queue) asArray ]
		ensure: [
			SystemChangeNotifier unsubscribe: queue reference.
			self removeSneak.
			SystemChangeNotifier flush ]
]
