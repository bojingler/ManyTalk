"PackageManager (ADR-014 §5; ADR-017 J; ADR-021 C.1, C.2, C.6, C.7; slice WS-C8.1): the one writer
of compound code modification, an actor the boot phase spawns and the image carries idle. A save
through PackageManager apply: compiles, installs and publishes the change record with the epoch
(the subscribers of SystemChangeNotifier see #methodAdded or #methodChanged); a class-side save
compiles in the metaclass's scope; a compile failure answers compileFailed and leaves nothing
changed; a save that names an epoch the manager has changed the selector since is stale and the
method is kept; a protected selector of a value class is refused with ProtectedSemanticsError's
text; a removal removes and publishes #methodRemoved, an unknown method or class is notFound; a
request from inside a transaction is refused before effect (TransactionEffectError, ADR-019
H.4); the one-writer property — two processes' saves of one selector, scripted so that the second
request is accepted while the first is held inside the manager between its compile and its
install, never interleave: the second compiles and installs after the first installed —; the
package registry (the manifests' names, a definition and a removal published as #packageDefined
and #packageRemoved, the refusals); the class changes unavailable until WS-C8.2; the changes,
results and refusals as values. Every test that subscribes withdraws its subscription, and the
fixture's probes are removed after each test."
Class {
	#name : #PackageManagerTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #running }
PackageManagerTest >> setUp [
	"A scratch package an earlier seed left behind is removed, so every seed starts clean."
	#(#'PackageManagerTest-Scratch' #'PackageManagerTest-Other') do: [ :each |
		PackageManager apply: (PackageRemoval name: each) ifRefused: [ :refusal | nil ] ]
]

{ #category : #running }
PackageManagerTest >> tearDown [
	"Remove the probes the test installed on the fixture, directly (the primitives stay legal outside the manager, ADR-021 C.1)."
	#(#probe #probeToo) do: [ :each |
		(PackageManagerFixture includesSelector: each) ifTrue: [ PackageManagerFixture removeSelector: each ] ].
	(PackageManagerFixture class includesSelector: #classProbe) ifTrue: [ PackageManagerFixture class removeSelector: #classProbe ].
	(PackageManagerValueFixture includesSelector: #labelSize) ifTrue: [ PackageManagerValueFixture removeSelector: #labelSize ]
]

{ #category : #support }
PackageManagerTest >> changesDuring: aBlock [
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

{ #category : #support }
PackageManagerTest >> saveOf: aString [
	"A save of aString into the fixture's instance side, filed under probing, without a staleness check."
	^ MethodSave behavior: PackageManagerFixture source: aString category: #probing
]

{ #category : #support }
PackageManagerTest >> managerQueuedRequests [
	"How many accepted messages wait for the manager's turn (RuntimeDiagnostics actors, §31.1)."
	| row |
	row := RuntimeDiagnostics actors detect: [ :each | (each at: 9) = PackageManager service identityHash ] ifNone: [ nil ].
	^ row isNil ifTrue: [ 0 ] ifFalse: [ row at: 4 ]
]

{ #category : #support }
PackageManagerTest >> indicesOf: aSymbol in: anArray [
	"Every index at which anArray holds aSymbol, in order."
	| indices |
	indices := OrderedCollection new.
	1 to: anArray size do: [ :index | (anArray at: index) == aSymbol ifTrue: [ indices add: index ] ].
	^ indices
]

{ #category : #tests }
PackageManagerTest >> testTheManagerIsAnActorTheImageCarries [
	"The boot phase spawned the service and the build saved it idle (ADR-017 H): a named actor with a bounded mailbox that admits by waiting, bound to a sealed class variable (ADR-014 §5)."
	| service row |
	service := PackageManager service.
	self assert: (service isKindOf: ActorReference).
	self assert: 'PackageManager' equals: service name.
	self assert: service isAccepting.
	self assert: PackageManager isActive.
	self assert: (RuntimeDiagnostics isSealed: PackageManager).
	row := RuntimeDiagnostics actors detect: [ :each | (each at: 9) = service identityHash ] ifNone: [ nil ].
	self assert: row notNil.
	self assert: PackageManager mailboxCapacity equals: (row at: 5)
]

{ #category : #tests }
PackageManagerTest >> testASaveInstallsTheMethodAndPublishesTheChange [
	"ADR-021 C.2: compile, install, the change record with the epoch after the change, the reply."
	| var changes var result |
	changes := self changesDuring: [ result := PackageManager apply: (self saveOf: 'probe ^ #first') ].
	self assert: (result isKindOf: CodeChangeResult).
	self deny: result isRefusal.
	self assert: #methodAdded equals: result kind.
	self assert: #PackageManagerFixture equals: result className.
	self assert: #instance equals: result side.
	self assert: #probe equals: result selector.
	self assert: #probing equals: result category.
	self assert: result warnings isEmpty.
	self assert: result isMethodChange.
	self assert: #first equals: PackageManagerFixture new probe.
	self assert: #probing equals: (PackageManagerFixture >> #probe) category.
	self assert: 'probe ^ #first' equals: (PackageManagerFixture >> #probe) sourceCode.
	self assert: 1 equals: changes size.
	self assert: #methodAdded equals: changes first kind.
	self assert: #PackageManagerFixture equals: changes first className.
	self assert: #instance equals: changes first side.
	self assert: #probe equals: changes first selector.
	self assert: result epoch equals: changes first epoch.
	self assert: result epoch <= RuntimeDiagnostics codeModificationEpoch.
	changes := self changesDuring: [ result := PackageManager apply: (self saveOf: 'probe ^ #second') ].
	self assert: #methodChanged equals: result kind.
	self assert: #second equals: PackageManagerFixture new probe.
	self assert: 1 equals: changes size.
	self assert: #methodChanged equals: changes first kind.
	self assert: result epoch equals: changes first epoch
]

{ #category : #tests }
PackageManagerTest >> testAClassSideSaveCompilesInTheMetaclassScope [
	| result |
	result := PackageManager apply: (MethodSave behavior: PackageManagerFixture class source: 'classProbe ^ self name' category: #probing).
	self assert: #class equals: result side.
	self assert: #methodAdded equals: result kind.
	self assert: #classProbe equals: result selector.
	self assert: (PackageManagerFixture class includesSelector: #classProbe).
	self assert: #PackageManagerFixture equals: PackageManagerFixture classProbe.
	self assert: #methodRemoved equals: (PackageManager apply: (MethodRemoval behavior: PackageManagerFixture class selector: #classProbe)) kind.
	self deny: (PackageManagerFixture class includesSelector: #classProbe)
]

{ #category : #tests }
PackageManagerTest >> testACompileFailureLeavesNothingChanged [
	"ADR-021 C.2 (1), D.2: the refusal compileFailed names the line, the column and the problem; nothing is installed, nothing published, the epoch unchanged."
	| epoch var changes var refusal |
	epoch := RuntimeDiagnostics codeModificationEpoch.
	changes := self changesDuring: [
		refusal := PackageManager apply: (self saveOf: 'probe ^ ') ifRefused: [ :each | each ] ].
	self assert: (refusal isKindOf: CodeChangeRefusal).
	self assert: refusal isRefusal.
	self assert: #compileFailed equals: refusal tag.
	self assert: (refusal text includesSubstring: '1:').
	self assert: (refusal text includesSubstring: 'expected').
	self assert: refusal epoch isNil.
	self assert: changes isEmpty.
	self deny: (PackageManagerFixture includesSelector: #probe).
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	self should: [ PackageManager apply: (self saveOf: 'probe ^ ') ] raise: CodeChangeRefused.
	refusal := [ PackageManager apply: (self saveOf: 'probe ^ undeclaredName') ]
		on: CodeChangeRefused
		do: [ :e | e return: e refusal ].
	self assert: #compileFailed equals: refusal tag.
	self assert: (refusal text includesSubstring: 'undeclaredName').
	self deny: (PackageManagerFixture includesSelector: #probe).
	"A source that is not a String cannot compile either."
	refusal := PackageManager apply: (MethodSave className: #PackageManagerFixture side: #instance source: 42 category: nil epoch: nil) ifRefused: [ :each | each ].
	self assert: #compileFailed equals: refusal tag
]

{ #category : #tests }
PackageManagerTest >> testAStaleSaveIsRefusedAndTheMethodKept [
	"ADR-021 C.2 (2): a save that names the epoch its requester read the method at is refused as stale when the method changed since — through the manager or behind its back, by a direct addSelector:withMethod: (SystemChangeNotifier's record of the method's last change) —; the refusal carries the epoch of that change, with which a second save overwrites, and the method is kept. A save without an epoch, or with the epoch of the method's last change, goes through; a change to another method is no staleness for this one."
	| first second third fourth var refusal |
	first := PackageManager apply: (self saveOf: 'probe ^ #first').
	second := PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'probe ^ #second' category: #probing epoch: first epoch).
	self assert: #methodChanged equals: second kind.
	self assert: second epoch > first epoch.
	refusal := PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'probe ^ #third' category: #probing epoch: first epoch) ifRefused: [ :each | each ].
	self assert: #stale equals: refusal tag.
	self assert: second epoch equals: refusal epoch.
	self assert: (refusal text includesSubstring: 'probe').
	self assert: #second equals: PackageManagerFixture new probe.
	third := PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'probe ^ #third' category: #probing epoch: second epoch).
	self assert: #third equals: PackageManagerFixture new probe.
	"Another selector is not stale; a removal through the manager is a change of the selector too."
	self assert: #methodAdded equals: (PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'probeToo ^ 2' category: #probing epoch: first epoch)) kind.
	PackageManager apply: (MethodRemoval behavior: PackageManagerFixture selector: #probe).
	refusal := PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'probe ^ #fourth' category: #probing epoch: third epoch) ifRefused: [ :each | each ].
	self assert: #stale equals: refusal tag.
	self deny: (PackageManagerFixture includesSelector: #probe).
	fourth := PackageManager apply: (self saveOf: 'probe ^ #fourth').
	self assert: #fourth equals: PackageManagerFixture new probe.
	"A change behind the manager's back is staleness too."
	PackageManagerFixture addSelector: #probe withMethod: (Compiler compile: 'probe ^ #direct' in: PackageManagerFixture classified: #probing).
	refusal := PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'probe ^ #fifth' category: #probing epoch: fourth epoch) ifRefused: [ :each | each ].
	self assert: #stale equals: refusal tag.
	self assert: refusal epoch > fourth epoch.
	self assert: #direct equals: PackageManagerFixture new probe.
	self assert: #methodChanged equals: (PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'probe ^ #fifth' category: #probing epoch: refusal epoch)) kind.
	self assert: #fifth equals: PackageManagerFixture new probe
]

{ #category : #tests }
PackageManagerTest >> testAProtectedSelectorOfAValueClassIsRefused [
	"ADR-021 C.2 (3), D.2; §28.3, §1.10: the install primitive refuses =, ==, hash and identityHash on a value class before effect, and the manager answers refused with ProtectedSemanticsError's text; nothing is published. An ordinary method of the value class is saved."
	| var changes var refusal |
	changes := self changesDuring: [
		refusal := PackageManager apply: (MethodSave behavior: PackageManagerValueFixture source: '= anObject ^ true' category: #comparing) ifRefused: [ :each | each ] ].
	self assert: #refused equals: refusal tag.
	self assert: #ProtectedSemanticsError equals: refusal reason.
	self assert: #(#=) equals: refusal properties.
	self assert: (refusal text includesSubstring: 'ProtectedSemanticsError').
	self assert: changes isEmpty.
	self deny: (PackageManagerValueFixture includesSelector: #=).
	refusal := PackageManager apply: (MethodSave behavior: PackageManagerValueFixture source: 'hash ^ 0' category: #comparing) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self deny: (PackageManagerValueFixture includesSelector: #hash).
	self should: [ PackageManager apply: (MethodSave behavior: PackageManagerValueFixture source: 'identityHash ^ 0' category: #comparing) ] raise: CodeChangeRefused.
	self assert: #methodAdded equals: (PackageManager apply: (MethodSave behavior: PackageManagerValueFixture source: 'labelSize ^ label size' category: #accessing)) kind.
	self assert: 3 equals: (PackageManagerValueFixture label: #abc) labelSize
]

{ #category : #tests }
PackageManagerTest >> testARemovalRemovesTheMethodAndPublishesTheChange [
	"ADR-021 C.2: removeSelector: and #methodRemoved; an unknown method or class is notFound."
	| var changes var result var refusal |
	PackageManager apply: (self saveOf: 'probe ^ #first').
	changes := self changesDuring: [ result := PackageManager apply: (MethodRemoval behavior: PackageManagerFixture selector: #probe) ].
	self assert: #methodRemoved equals: result kind.
	self assert: #probe equals: result selector.
	self assert: #instance equals: result side.
	self assert: result category isNil.
	self deny: (PackageManagerFixture includesSelector: #probe).
	self assert: 1 equals: changes size.
	self assert: #methodRemoved equals: changes first kind.
	self assert: #probe equals: changes first selector.
	self assert: result epoch equals: changes first epoch.
	changes := self changesDuring: [
		refusal := PackageManager apply: (MethodRemoval behavior: PackageManagerFixture selector: #probe) ifRefused: [ :each | each ] ].
	self assert: #notFound equals: refusal tag.
	self assert: changes isEmpty.
	refusal := PackageManager apply: (MethodRemoval className: #NoSuchClassAnywhere side: #instance selector: #probe) ifRefused: [ :each | each ].
	self assert: #notFound equals: refusal tag.
	refusal := PackageManager apply: (MethodSave className: #NoSuchClassAnywhere side: #class source: 'probe ^ 1' category: nil epoch: nil) ifRefused: [ :each | each ].
	self assert: #notFound equals: refusal tag.
	self should: [ PackageManager apply: (MethodRemoval behavior: PackageManagerFixture selector: #probe) ] raise: CodeChangeRefused
]

{ #category : #tests }
PackageManagerTest >> testARequestInsideATransactionIsRefusedBeforeEffect [
	"ADR-019 H.4; ADR-021 C.1: a request to the manager is a service request, refused before effect inside a transaction — the send itself, so nothing is compiled, installed or published and the epoch is unchanged."
	| epoch var changes |
	epoch := RuntimeDiagnostics codeModificationEpoch.
	changes := self changesDuring: [
		self should: [ Transaction atomic: [ PackageManager apply: (self saveOf: 'probe ^ #first') ] ] raise: TransactionEffectError.
		self should: [ Transaction atomic: [ PackageManager apply: (MethodRemoval behavior: PackageManagerFixture selector: #untouched) ifRefused: [ :each | each ] ] ] raise: TransactionEffectError.
		self should: [ Transaction atomic: [ PackageManager apply: (PackageDefinition name: #'PackageManagerTest-Scratch') ] ] raise: TransactionEffectError.
		self should: [ Transaction atomic: [ PackageManager packageNames ] ] raise: TransactionEffectError ].
	self assert: changes isEmpty.
	self deny: (PackageManagerFixture includesSelector: #probe).
	self assert: (PackageManagerFixture includesSelector: #untouched).
	self deny: (PackageManager includesPackage: #'PackageManagerTest-Scratch').
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	"An argument that is not a change is refused before anything is sent, inside or outside."
	self should: [ PackageManager apply: 3 ] raise: InvalidArgument.
	self should: [ Transaction atomic: [ PackageManager apply: 3 ] ] raise: InvalidArgument
]

{ #category : #tests }
PackageManagerTest >> testTwoProcessesCompoundChangesNeverInterleaveInTheManager [
	"ADR-021 C.1: the manager's turn is the structured-op lock of ADR-011. Process A's save is held inside the manager between its compile and its install (#packageManagerCompiled, the manager's first arrival) until the test's second save of the same selector has been accepted into the mailbox (#secondRequestAccepted). B's request waits for A's turn to end, so B's compile and install come after A's install: the changes are published in that order, B's source is what the method holds, and the manager's second arrival at #packageManagerCompiled follows the release — where two plain processes that compiled and then installed could have interleaved into a lost update."
	| script var changes var a var b var trace |
	script := ScheduleScript named: #oneWriter.
	script checkpoint: #secondRequestAccepted.
	script checkpoint: #packageManagerCompiled for: 'PackageManager' occurrence: 1.
	script order: #secondRequestAccepted before: #packageManagerCompiled.
	changes := self changesDuring: [
		self runSchedule: script during: [
			a := [ PackageManager apply: (MethodSave className: #PackageManagerFixture side: #instance source: 'probe ^ #a' category: #probing epoch: nil) ] future.
			Checkpoint await: #packageManagerCompiled.
			b := [ PackageManager apply: (MethodSave className: #PackageManagerFixture side: #instance source: 'probe ^ #b' category: #probing epoch: nil) ] future.
			[ self managerQueuedRequests >= 1 ] whileFalse: [ Processor yield ].
			self deny: (PackageManagerFixture includesSelector: #probe).
			Checkpoint reach: #secondRequestAccepted.
			self assert: #methodAdded equals: a value kind.
			self assert: #methodChanged equals: b value kind.
			trace := RuntimeDiagnostics checkpointTrace ] ].
	self assert: #b equals: PackageManagerFixture new probe.
	self assert: a value epoch < b value epoch description: 'epochs ', a value epoch printString, ' ', b value epoch printString.
	self assert: #(#methodAdded #methodChanged) equals: (changes collect: [ :each | each kind ]) asArray.
	self assert: (changes allSatisfy: [ :each | each selector == #probe ]).
	self assert: 2 equals: (self indicesOf: #packageManagerCompiled in: trace) size.
	self
		assert: (self indicesOf: #packageManagerCompiled in: trace) last > (trace indexOf: #secondRequestAccepted)
		description: 'the second compile did not follow the release: ', trace printString
]

{ #category : #tests }
PackageManagerTest >> testPackagesAreDefinedAndRemovedThroughTheManager [
	"ADR-021 C.1, C.6, C.7: the registry holds the packages the image was built from; a definition joins it and publishes #packageDefined (already defined or an unknown requirement: refused); a removal refuses a package with classes or one another package requires, publishes #packageRemoved otherwise; an unknown one is notFound."
	| name names system systemRecord var changes var result var refusal record |
	name := #'PackageManagerTest-Scratch'.
	self assert: (PackageManager packageNames includes: #System).
	self assert: (PackageManager packageNames includes: #'Kernel-Tests').
	self assert: PackageManager packageNames isReadOnly.
	self assert: (PackageManager includesPackage: #'Kernel-Shared').
	self deny: (PackageManager includesPackage: name).
	self assert: #System equals: (PackageManager packageNamed: #System) name.
	"The registry starts from the packages the image was built from (Smalltalk packages, WS-B7.1):
	every manifest's name is there — one request —, and a record is the manifest's Package."
	names := PackageManager packageNames.
	self assert: (Smalltalk packages allSatisfy: [ :each | names includes: each name ]).
	system := Smalltalk packages detect: [ :each | each name == #System ].
	systemRecord := PackageManager packageNamed: #System.
	self assert: (systemRecord isKindOf: Package).
	self assert: system requires asArray equals: systemRecord requires asArray.
	self assert: system temporaries equals: systemRecord temporaries.
	self assert: (PackageManager packageNamed: name) isNil.
	changes := self changesDuring: [
		result := PackageManager apply: (PackageDefinition name: name requires: #(#System #'Kernel-Tests') comment: 'A scratch package of PackageManagerTest.') ].
	self assert: #packageDefined equals: result kind.
	self assert: name equals: result className.
	self assert: result side isNil.
	self deny: result isMethodChange.
	self assert: (PackageManager includesPackage: name).
	self assert: (PackageManager packageNames includes: name).
	record := PackageManager packageNamed: name.
	self assert: (record isKindOf: Package).
	self assert: name equals: record name.
	self assert: #(#System #'Kernel-Tests') equals: record requires.
	self assert: 'A scratch package of PackageManagerTest.' equals: record comment.
	self assert: #immutable equals: record temporaries.
	self assert: #immutable equals: record classVariables.
	self assert: 1 equals: changes size.
	self assert: #packageDefined equals: changes first kind.
	self assert: name equals: changes first className.
	self assert: changes first selector isNil.
	self assert: result epoch equals: changes first epoch.
	refusal := PackageManager apply: (PackageDefinition name: name) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	refusal := PackageManager apply: (PackageDefinition name: #'PackageManagerTest-Other' requires: #(#NoSuchPackageAnywhere) comment: nil) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self deny: (PackageManager includesPackage: #'PackageManagerTest-Other').
	PackageManager apply: (PackageDefinition name: #'PackageManagerTest-Other' requires: { name } comment: nil).
	refusal := PackageManager apply: (PackageRemoval name: name) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: (refusal text includesSubstring: 'PackageManagerTest-Other').
	self assert: #packageRemoved equals: (PackageManager apply: (PackageRemoval name: #'PackageManagerTest-Other')) kind.
	changes := self changesDuring: [ result := PackageManager apply: (PackageRemoval name: name) ].
	self assert: #packageRemoved equals: result kind.
	self assert: name equals: result className.
	self deny: (PackageManager includesPackage: name).
	self assert: 1 equals: changes size.
	self assert: #packageRemoved equals: changes first kind.
	self assert: result epoch equals: changes first epoch.
	refusal := PackageManager apply: (PackageRemoval name: name) ifRefused: [ :each | each ].
	self assert: #notFound equals: refusal tag.
	refusal := PackageManager apply: (PackageRemoval name: #System) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: (refusal text includesSubstring: 'class').
	self assert: (PackageManager includesPackage: #System).
	self should: [ PackageManager apply: (PackageRemoval name: #'Kernel-Shared') ] raise: CodeChangeRefused
]

{ #category : #tests }
PackageManagerTest >> testClassChangesAreUnavailableUntilTheirSlice [
	"ADR-021 C.3-C.6: ClassSave, ClassUpdate and ClassRemoval are declared as values and answered with unavailable until slice WS-C8.2 applies them; nothing changes."
	| var refusal |
	refusal := PackageManager apply: (ClassSave package: #'Kernel-Tests' definition: 'Class { #name : #PackageManagerScratch, #superclass : #IdentityObject }' comment: 'scratch') ifRefused: [ :each | each ].
	self assert: #unavailable equals: refusal tag.
	self assert: (refusal text includesSubstring: 'WS-C8.2').
	self deny: (Smalltalk includesKey: #PackageManagerScratch).
	refusal := PackageManager apply: (ClassUpdate className: #PackageManagerFixture definition: 'Class { #name : #PackageManagerFixture, #superclass : #IdentityObject }' comment: 'changed') ifRefused: [ :each | each ].
	self assert: #unavailable equals: refusal tag.
	refusal := PackageManager apply: (ClassRemoval className: #PackageManagerFixture) ifRefused: [ :each | each ].
	self assert: #unavailable equals: refusal tag.
	self assert: (Smalltalk includesKey: #PackageManagerFixture).
	self should: [ PackageManager apply: (ClassRemoval className: #PackageManagerFixture) ] raise: CodeChangeRefused
]

{ #category : #tests }
PackageManagerTest >> testChangesResultsAndRefusalsAreValues [
	"The CodeChange hierarchy, CodeChangeResult and CodeChangeRefusal are values that cross the manager's boundary as data (the method changes and the refusals reference-free, ADR-016 §2); their arguments are checked before anything is sent."
	| save result refusal refused |
	save := MethodSave behavior: PackageManagerFixture source: 'probe ^ 1' category: #probing epoch: 7.
	self assert: save isValue.
	self assert: (RuntimeDiagnostics isReferenceFree: save).
	self assert: save equals: (MethodSave className: #PackageManagerFixture side: #instance source: 'probe ^ 1' category: #probing epoch: 7).
	self assert: #methodSave equals: save kind.
	self assert: save isMethodChange.
	self deny: save isClassSide.
	self assert: 7 equals: save epoch.
	self assert: (MethodRemoval behavior: PackageManagerFixture class selector: #probe) isClassSide.
	self assert: (RuntimeDiagnostics isReferenceFree: (MethodRemoval behavior: PackageManagerFixture class selector: #probe)).
	self assert: (RuntimeDiagnostics isReferenceFree: (PackageRemoval name: #X)).
	self assert: (RuntimeDiagnostics isReferenceFree: (ClassRemoval className: #X)).
	self assert: #(#System) equals: (PackageDefinition name: #X requires: #(#System) comment: 'c') requires.
	self assert: (PackageDefinition name: 'X') name == #X.
	self assert: (ClassSave package: #X definition: 'Class { }' comment: nil newVersion: true methods: { { #instance. 'foo ^ 1'. #accessing } }) newVersion.
	self assert: #(#instance 'foo ^ 1' #accessing) equals: (ClassSave package: #X definition: 'Class { }' comment: nil newVersion: true methods: { { #instance. 'foo ^ 1'. #accessing } }) methods first.
	self deny: (PackageDefinition name: #X) isMethodChange.
	result := CodeChangeResult kind: #methodAdded className: #X side: #instance selector: #foo category: #a epoch: 3 warnings: #().
	self assert: result isValue.
	self deny: result isRefusal.
	self assert: result isMethodChange.
	self assert: result warnings isReadOnly.
	self assert: result equals: (CodeChangeResult kind: #methodAdded className: #X side: #instance selector: #foo category: #a epoch: 3 warnings: #()).
	refusal := CodeChangeRefusal stale: 'changed' epoch: 4.
	self assert: refusal isValue.
	self assert: (RuntimeDiagnostics isReferenceFree: refusal).
	self assert: refusal isRefusal.
	self assert: #stale equals: refusal tag.
	self assert: 4 equals: refusal epoch.
	self assert: refusal properties isNil.
	self assert: refusal reason isNil.
	refused := CodeChangeRefusal tag: #refused text: 'no' reason: #BoundaryViolation properties: #('probe').
	self assert: #BoundaryViolation equals: refused reason.
	self assert: #(#probe) equals: refused properties.
	self assert: refused properties isReadOnly.
	self assert: #(#compileFailed #stale #refused #unavailable #notFound) equals: CodeChangeRefusal tags.
	self should: [ CodeChangeRefusal tag: #whatever text: 'x' ] raise: InvalidArgument.
	self should: [ MethodSave className: #X side: #nowhere source: 'x' category: nil epoch: nil ] raise: InvalidArgument.
	self should: [ MethodRemoval className: #X side: #instance selector: 'notASymbol' ] raise: InvalidArgument.
	self should: [ PackageDefinition name: 3 ] raise: InvalidArgument.
	self should: [ PackageManager apply: 'MethodSave' ifRefused: [ :each | each ] ] raise: InvalidArgument
]
