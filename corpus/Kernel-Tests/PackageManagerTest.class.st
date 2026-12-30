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
and #packageRemoved, the refusals); the class kinds of slice WS-C8.2 (ADR-021 C.3-C.7) — a
definition, an ordinary header change, a header that changes nothing, a new version and a removal
published as #classDefined, #classChanged, nothing, #classVersioned and #classRemoved with their
epochs and D.1's { name, kind, version }, a class created into a package of the registry only,
two processes' definitions of one name scripted to interleave never interleaving inside the
manager, the removal's refusals (a kernel class, a class with subclasses) and Smalltalk
removeKey:'s announcements —; since slice WS-K7 a method change naming a name no class is bound
to — a removed class, every version of a name unbound — refused before effect as a missing class
is, the bound version reached while there is one, and the classes of a package read from the
global table as the class hierarchy's walk selected them; the changes, results and refusals as
values. Every test that
subscribes withdraws its subscription, and the fixture's probes are removed after each test; the
class tests define their classes into packages of their own under fresh names and remove them.
Since slice WS-E9.1 (ADR-022 J row 7) the selector index: implementorsOf: as a walk of the global
table finds the implementors, as read-only values, and the index maintained in place by every
change the manager applies, never walked again for one. Since slice WS-K42 (ADR-035 K.4 item 3)
a package redefined in place: its requirements and comment replaced, #packageChanged published,
#noChange for a record that stays, and the refusals — notFound, an unknown requirement, a cycle,
inside a transaction. Since slice WS-K43 a class whose class side overrides name is still its
defined name (Behavior nameOf:) to the manager, its results and its records, from its definition
to its removal."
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
PackageManagerTest >> testIdentityIsNeitherDefinedNorSubclassed [
	"§1.7.4 and the administrator's decision D190, through the manager the browser, MCP and a load
	from disk go through: a MethodSave of ==, ~~, ~= or identityHash, on either side of a class, is
	refused with the compilers' policy error, nothing installed; a ClassSave under
	UndefinedObject, True or False is refused with the text that says why, and so is a new version
	of an existing class re-parented under one of them (a migration): nothing is defined and the
	class keeps its superclass; a new version of True itself is refused (a kernel class's)."
	| package name |
	package := self scratchPackageNamed: 'PMIdentity'.
	name := self freshName: 'PMIdentity'.
	[ | var refusal |
	#('== anObject ^ true' '~~ anObject ^ false' '~= anObject ^ false' 'identityHash ^ 7') do: [ :source |
		{ PackageManagerFixture. PackageManagerFixture class } do: [ :behavior |
			refusal := PackageManager apply: (MethodSave behavior: behavior source: source category: #comparing) ifRefused: [ :each | each ].
			self assert: (refusal text includesSubstring: 'no class defines them (§1.7.4)') description: refusal text ] ].
	Behavior protectedSelectors do: [ :selector |
		self deny: (PackageManagerFixture includesSelector: selector).
		self deny: (PackageManagerFixture class includesSelector: selector) ].
	#(#UndefinedObject #True #False) do: [ :superclass |
		refusal := PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #' , superclass , ' }' comment: nil) ifRefused: [ :each | each ].
		self assert: (refusal text includesSubstring: (ClassDefinitionReader unsubclassableMessageFor: superclass)) description: refusal text ].
	self deny: (Smalltalk includesKey: name).
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject }' comment: nil).
	refusal := PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #False }' comment: nil newVersion: true methods: #()) ifRefused: [ :each | each ].
	self assert: (refusal text includesSubstring: (ClassDefinitionReader unsubclassableMessageFor: #False)) description: refusal text.
	self assert: (Smalltalk at: name) superclass == IdentityObject.
	refusal := PackageManager apply: (ClassSave package: package definition: 'Class { #name : #True, #superclass : #Boolean, #kind : #value }' comment: nil newVersion: true methods: #()) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: true class == True ]
		ensure: [ PackageManager apply: (PackageRemoval name: package) ifRefused: [ :each | nil ] ]
]

{ #category : #tests }
PackageManagerTest >> testAProtectedSelectorOfAValueClassIsRefused [
	"ADR-021 C.2 (3), D.2; §28.3, §1.10: the install primitive refuses = and hash on a value class before effect — ==, ~~, ~= and identityHash the compiler, on any class —, and the manager answers refused with ProtectedSemanticsError's text; nothing is published. An ordinary method of the value class is saved."
	| var changes var refusal |
	changes := self changesDuring: [
		refusal := PackageManager apply: (MethodSave behavior: PackageManagerValueFixture source: '= anObject ^ true' category: #comparing) ifRefused: [ :each | each ] ].
	self assert: #refused equals: refusal tag.
	self assert: #ProtectedSemanticsError equals: refusal reason.
	self assert: #(#=) asArray equals: refusal properties.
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
	self assert: #(#methodAdded #methodChanged) asArray equals: (changes collect: [ :each | each kind ]) asArray.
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
	self assert: #(#System #'Kernel-Tests') asArray equals: record requires.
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
PackageManagerTest >> testAPackageIsRedefinedInPlaceThroughTheManager [
	"Slice WS-K42 (ADR-035 K.4 item 3; ADR-021 C.6, C.7): a PackageDefinition that redefines replaces the record of a package the registry holds — its requirements and its comment, its policies kept — and publishes #packageChanged; a record that would stay as it is answers #noChange and publishes nothing; a package the registry does not hold is notFound, an unknown requirement and a cycle — through another package, or the package itself — are refused before effect; inside a transaction the request is refused; the redefinition is a value."
	| first second |
	first := self scratchPackageNamed: 'PMRedefined'.
	second := self freshName: 'PMRequiring'.
	PackageManager apply: (PackageDefinition name: second requires: { first } comment: nil).
	[ | var changes var result var refusal record |
	changes := self changesDuring: [
		result := PackageManager apply: (PackageDefinition redefining: first requires: #(#System #'Kernel-Tests') comment: 'Redefined by PackageManagerTest.') ].
	self assert: #packageChanged equals: result kind.
	self assert: first equals: result className.
	record := PackageManager packageNamed: first.
	self assert: #(#System #'Kernel-Tests') asArray equals: record requires asArray.
	self assert: 'Redefined by PackageManagerTest.' equals: record comment.
	self assert: #immutable equals: record temporaries.
	self assert: #immutable equals: record classVariables.
	self assert: 1 equals: changes size.
	self assert: #packageChanged equals: changes first kind.
	self assert: first equals: changes first className.
	self assert: first equals: changes first package.
	self assert: changes first isPackageChange.
	self assert: result epoch equals: changes first epoch.
	changes := self changesDuring: [
		result := PackageManager apply: (PackageDefinition redefining: first requires: #(#System #'Kernel-Tests') comment: 'Redefined by PackageManagerTest.') ].
	self assert: #noChange equals: result kind.
	self assert: changes isEmpty.
	result := PackageManager apply: (PackageDefinition redefining: first requires: #(#System) comment: nil).
	self assert: #packageChanged equals: result kind.
	self assert: #(#System) asArray equals: (PackageManager packageNamed: first) requires asArray.
	self assert: (PackageManager packageNamed: first) comment isNil.
	changes := self changesDuring: [
		refusal := PackageManager apply: (PackageDefinition redefining: first requires: #(#NoSuchPackageAnywhere) comment: 'x') ifRefused: [ :each | each ].
		self assert: #refused equals: refusal tag.
		self assert: (refusal text includesSubstring: 'NoSuchPackageAnywhere').
		refusal := PackageManager apply: (PackageDefinition redefining: first requires: { #System. second } comment: 'x') ifRefused: [ :each | each ].
		self assert: #refused equals: refusal tag.
		self assert: (refusal text includesSubstring: 'would require itself').
		self assert: (refusal text includesSubstring: first asString, ' requires ', second asString, ', which requires ', first asString).
		refusal := PackageManager apply: (PackageDefinition redefining: first requires: { first } comment: 'x') ifRefused: [ :each | each ].
		self assert: #refused equals: refusal tag.
		self assert: (refusal text includesSubstring: first asString, ' requires ', first asString).
		refusal := PackageManager apply: (PackageDefinition redefining: #'PackageManagerTest-NoSuchPackage' requires: #() comment: nil) ifRefused: [ :each | each ].
		self assert: #notFound equals: refusal tag.
		self should: [ Transaction atomic: [ PackageManager apply: (PackageDefinition redefining: first requires: #() comment: 'x') ] ] raise: TransactionEffectError ].
	self assert: changes isEmpty.
	self assert: #(#System) asArray equals: (PackageManager packageNamed: first) requires asArray.
	self assert: (PackageManager packageNamed: first) comment isNil.
	self deny: (PackageManager includesPackage: #'PackageManagerTest-NoSuchPackage').
	"A redefinition is a value, and a definition is no redefinition."
	self assert: (PackageDefinition redefining: #X requires: #(#System) comment: 'c') redefines.
	self deny: (PackageDefinition name: #X requires: #(#System) comment: 'c') redefines.
	self deny: (PackageDefinition redefining: #X requires: #() comment: nil) = (PackageDefinition name: #X requires: #() comment: nil).
	self assert: (PackageDefinition redefining: #X requires: #() comment: nil) isValue.
	self should: [ PackageDefinition redefining: 3 requires: #() comment: nil ] raise: InvalidArgument ]
		ensure: [
			PackageManager apply: (PackageRemoval name: second) ifRefused: [ :each | each ].
			PackageManager apply: (PackageRemoval name: first) ifRefused: [ :each | each ] ]
]

{ #category : #support }
PackageManagerTest >> freshName: aString [
	"A name no run has used: the prefix with the identity hash of a fresh object."
	^ (aString , (Array new: 1) identityHash printString , 'x') asSymbol
]

{ #category : #support }
PackageManagerTest >> unlinkedName: aString [
	"A fresh name that no class carries. The classes of earlier seeds stay linked, and of a million identity hashes some hundred come twice."
	| var name |
	[ name := self freshName: aString.
	  (Smalltalk classNamed: name) isNil ] whileFalse.
	^ name
]

{ #category : #support }
PackageManagerTest >> scratchPackageNamed: aString [
	"A package defined at run time under a fresh name (ADR-021 C.6): every seed of a soak has its own."
	| name |
	name := self freshName: aString.
	PackageManager apply: (PackageDefinition name: name requires: #() comment: 'A scratch package of PackageManagerTest.').
	^ name
]

{ #category : #tests }
PackageManagerTest >> testClassChangesArePublishedWithTheirKindsAndEpochs [
	"ADR-021 C.3-C.7 (slice WS-C8.2): a definition publishes #classDefined, an ordinary header change #classChanged, a new version #classVersioned and a removal #classRemoved, each record with the epoch read after its change, which the result carries with D.1's { name, kind, version }; a header that changes nothing answers #noChange and publishes nothing; a class goes into a package the registry holds only, never the kernel's."
	| package name header changes var defined var changed var same var versioned var removed var refusal |
	package := self scratchPackageNamed: 'PMClasses'.
	name := self freshName: 'PMClass'.
	header := 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''a'' ], #category : ''PM'' }'.
	changes := self changesDuring: [
		defined := PackageManager apply: (ClassSave package: package definition: header comment: 'first' newVersion: false methods: { { #instance. 'a ^ a'. #accessing } }).
		changed := PackageManager apply: (ClassUpdate className: name definition: header comment: 'second').
		same := PackageManager apply: (ClassUpdate className: name definition: header comment: nil).
		versioned := PackageManager apply: (ClassSave package: package definition: ('Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''a'', ''b'' ], #category : ''PM'' }') comment: 'third' newVersion: true methods: #()).
		removed := PackageManager apply: (ClassRemoval className: name) ].
	self assert: #(#classDefined #classChanged #classVersioned #classRemoved) asArray equals: (changes collect: [ :each | each kind ]) asArray.
	self assert: (changes allSatisfy: [ :each | each className == name and: [ each side isNil and: [ each selector isNil ] ] ]).
	self assert: { defined epoch. changed epoch. versioned epoch. removed epoch } equals: (changes collect: [ :each | each epoch ]) asArray.
	self assert: defined epoch < changed epoch.
	self assert: changed epoch < versioned epoch.
	self assert: versioned epoch < removed epoch.
	self assert: #(1 1 2 2) asArray equals: { defined version. changed version. versioned version. removed version }.
	self assert: #(#identity #identity #identity #identity) asArray equals: { defined classKind. changed classKind. versioned classKind. removed classKind }.
	self assert: { package. package. package. package } equals: { defined package. changed package. versioned package. removed package }.
	self assert: #noChange equals: same kind.
	self assert: name equals: same className.
	self assert: changed epoch <= same epoch.
	self assert: same epoch < versioned epoch.
	self deny: (Smalltalk includesKey: name).
	refusal := PackageManager apply: (ClassSave package: #NoSuchPackageAnywhere definition: header comment: nil) ifRefused: [ :each | each ].
	self assert: #notFound equals: refusal tag.
	refusal := PackageManager apply: (ClassSave package: #'Kernel-Tests' definition: header comment: nil) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: #(#package) asArray equals: refusal properties.
	refusal := PackageManager apply: (ClassSave package: package definition: 'Class { #name : ' comment: nil) ifRefused: [ :each | each ].
	self assert: #compileFailed equals: refusal tag.
	self deny: (Smalltalk includesKey: name).
	self assert: #packageRemoved equals: (PackageManager apply: (PackageRemoval name: package)) kind
]

{ #category : #tests }
PackageManagerTest >> testTwoProcessesClassDefinitionsNeverInterleaveInTheManager [
	"ADR-021 C.1 for class definitions: process A's definition of a class is held inside the manager between the compile of its methods and its primDefine: (#packageManagerCompiled, the manager's first arrival) until the test's second definition of the same name has been accepted into the mailbox (#secondDefinitionAccepted). B's request waits for A's turn to end, so B finds the name bound and is refused, and exactly one class bears the name — where two plain processes that checked the name and then defined could both have bound it, the second silently replacing the first. The classes bearing the name are counted among IdentityObject's direct subclasses, where both headers put a class (primBind links and binds in one publication, and a replaced class stays linked, retired: §28.6.6), not in Smalltalk allClasses: that sorts by name every linked class, the retired and removed ones of the whole session among them, and in the release gate's 1000-seed soak the earlier tests had left some 29 000, so each seed took about 4 s (slice WS-K8)."
	| package name script var changes var a var b var trace |
	package := self scratchPackageNamed: 'PMInterleave'.
	name := self freshName: 'PMInterleaved'.
	script := ScheduleScript named: #oneClassWriter.
	script checkpoint: #secondDefinitionAccepted.
	script checkpoint: #packageManagerCompiled for: 'PackageManager' occurrence: 1.
	script order: #secondDefinitionAccepted before: #packageManagerCompiled.
	changes := self changesDuring: [
		self runSchedule: script during: [
			a := [ PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''fromA'' ] }' comment: 'A') ifRefused: [ :each | each ] ] future.
			Checkpoint await: #packageManagerCompiled.
			b := [ PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''fromB'' ] }' comment: 'B') ifRefused: [ :each | each ] ] future.
			[ self managerQueuedRequests >= 1 ] whileFalse: [ Processor yield ].
			self deny: (Smalltalk includesKey: name).
			Checkpoint reach: #secondDefinitionAccepted.
			self assert: #classDefined equals: a value kind.
			self assert: #refused equals: b value tag.
			trace := RuntimeDiagnostics checkpointTrace ] ].
	self assert: #(#fromA) asArray equals: ((Smalltalk at: name) instanceVariableNames collect: [ :each | each asSymbol ]) asArray.
	self assert: 'A' equals: (Smalltalk at: name) comment.
	self assert: 1 equals: (IdentityObject subclasses count: [ :each | each name == name ]).
	self assert: #(#classDefined) asArray equals: (changes collect: [ :each | each kind ]) asArray.
	self assert: (b value text includesSubstring: 'exists').
	self assert: 1 equals: (self indicesOf: #packageManagerCompiled in: trace) size.
	self
		assert: (trace indexOf: #secondDefinitionAccepted) < (self indicesOf: #packageManagerCompiled in: trace) first
		description: 'the first definition passed its checkpoint before the release: ', trace printString.
	PackageManager apply: (ClassRemoval className: name).
	PackageManager apply: (PackageRemoval name: package)
]

{ #category : #tests }
PackageManagerTest >> testAClassIsRemovedThroughTheManager [
	"ADR-021 C.6: a class of the kernel's packages and a class with subclasses are refused, the refusal naming them; otherwise Smalltalk removeKey: unbinds the name and publishes #classRemoved, and the class object is left to reachability — retired, still linked, its instances working —, so its package can be removed. Smalltalk removeKey: publishes #classRemoved for a class and #globalBound for another global."
	| package baseName subName base instance var refusal var changes global |
	package := self scratchPackageNamed: 'PMRemoval'.
	baseName := self freshName: 'PMBase'.
	subName := self freshName: 'PMSub'.
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , baseName , ', #superclass : #IdentityObject }' comment: nil newVersion: false methods: { { #instance. 'answer ^ 42'. #accessing } }).
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , subName , ', #superclass : #' , baseName , ' }' comment: nil).
	base := Smalltalk at: baseName.
	instance := base new.
	refusal := PackageManager apply: (ClassRemoval className: #OrderedCollection) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: #(#package) asArray equals: refusal properties.
	self assert: (Smalltalk includesKey: #OrderedCollection).
	refusal := PackageManager apply: (ClassRemoval className: baseName) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: { subName } equals: refusal properties asArray.
	refusal := PackageManager apply: (PackageRemoval name: package) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: { baseName. subName } equals: (PackageManager classNamesInPackage: package) asArray.
	changes := self changesDuring: [
		self assert: #classRemoved equals: (PackageManager apply: (ClassRemoval className: subName)) kind.
		self assert: #classRemoved equals: (PackageManager apply: (ClassRemoval className: baseName)) kind ].
	self assert: #(#classRemoved #classRemoved) asArray equals: (changes collect: [ :each | each kind ]) asArray.
	self assert: { subName. baseName } equals: (changes collect: [ :each | each className ]) asArray.
	self deny: (Smalltalk includesKey: baseName).
	self assert: (PackageManager isRetired: base).
	self assert: (IdentityObject subclasses includes: base).
	self assert: 42 equals: instance answer.
	self assert: #notFound equals: (PackageManager apply: (ClassRemoval className: baseName) ifRefused: [ :each | each ]) tag.
	self assert: (PackageManager classNamesInPackage: package) isEmpty.
	self assert: #packageRemoved equals: (PackageManager apply: (PackageRemoval name: package)) kind.
	global := self freshName: 'PMGlobal'.
	Smalltalk at: global put: 7.
	changes := self changesDuring: [ self assert: 7 equals: (Smalltalk removeKey: global) ].
	self assert: #(#globalBound) asArray equals: (changes collect: [ :each | each kind ]) asArray.
	self deny: (Smalltalk includesKey: global).
	self should: [ Smalltalk removeKey: global ] raise: KeyNotFound
]

{ #category : #tests }
PackageManagerTest >> testAMethodChangeNamingNoBoundClassIsRefusedBeforeEffect [
	"Slice WS-K7 (ADR-021 C.5, C.6; the notes of slice E8.2, departure 15): a method change finds its class as a class change does, the class bound to its name. While a version is bound, a save and a removal naming the name reach it and never its retired predecessor. A save and a removal naming a removed class, or a name whose versions were all unbound — still linked, so that Smalltalk classNamed: finds one —, are refused before effect as a missing class is (notFound): nothing installed or removed, nothing published, the epoch unchanged."
	| package name removedName first second removed found epoch var changes var refusal |
	package := self scratchPackageNamed: 'PMBound'.
	name := self unlinkedName: 'PMVersioned'.
	removedName := self unlinkedName: 'PMRemoved'.
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''a'' ] }' comment: nil newVersion: false methods: { { #instance. 'kept ^ 1'. #probing } }).
	first := Smalltalk at: name.
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''a'', ''b'' ] }' comment: nil newVersion: true methods: #()).
	second := Smalltalk at: name.
	self deny: first == second.
	self assert: (PackageManager isRetired: first).
	self assert: #methodAdded equals: (PackageManager apply: (MethodSave className: name side: #instance source: 'probe ^ #current' category: #probing epoch: nil)) kind.
	self assert: (second includesSelector: #probe).
	self deny: (first includesSelector: #probe).
	self assert: #methodRemoved equals: (PackageManager apply: (MethodRemoval className: name side: #instance selector: #probe)) kind.
	self deny: (second includesSelector: #probe).
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , removedName , ', #superclass : #IdentityObject }' comment: nil newVersion: false methods: { { #instance. 'kept ^ 2'. #probing } }).
	removed := Smalltalk at: removedName.
	PackageManager apply: (ClassRemoval className: removedName).
	PackageManager apply: (ClassRemoval className: name).
	self deny: (Smalltalk includesKey: name).
	self assert: (Smalltalk classNamed: removedName) == removed description: 'a removed class is found by its name'.
	found := Smalltalk classNamed: name.
	self assert: (found == first or: [ found == second ]) description: 'one of the unbound versions is found by their name'.
	epoch := RuntimeDiagnostics codeModificationEpoch.
	changes := self changesDuring: [
		{ { name. #instance }. { name. #class }. { removedName. #instance } } do: [ :pair |
			refusal := PackageManager apply: (MethodSave className: (pair at: 1) side: (pair at: 2) source: 'probe ^ #unbound' category: #probing epoch: nil) ifRefused: [ :each | each ].
			self assert: #notFound equals: refusal tag.
			self assert: 'no class named ' , (pair at: 1) printString equals: refusal text.
			refusal := PackageManager apply: (MethodRemoval className: (pair at: 1) side: #instance selector: #kept) ifRefused: [ :each | each ].
			self assert: #notFound equals: refusal tag ].
		self should: [ PackageManager apply: (MethodSave behavior: removed source: 'probe ^ #unbound' category: #probing) ] raise: CodeChangeRefused ].
	self assert: changes isEmpty description: 'published: ' , changes printString.
	self assert: epoch equals: RuntimeDiagnostics codeModificationEpoch.
	{ first. second. removed } do: [ :each |
		self deny: (each includesSelector: #probe).
		self deny: (each class includesSelector: #probe).
		self assert: (each includesSelector: #kept) ].
	self assert: #packageRemoved equals: (PackageManager apply: (PackageRemoval name: package)) kind
]

{ #category : #tests }
PackageManagerTest >> testTheManagerGoesByTheDefinedNameOfAClassThatOverridesName [
	"Slice WS-K43 (ADR-021 C.5, C.6; section 28.6.6; decision D6): a class whose class side overrides name is still its defined name to the manager and to its records. Behavior nameOf: answers the name the class was defined under, and its metaclass's with ' class', without a message to it (InvalidArgument for anything but a behavior); the definition's result and #classDefined name the class so, it is not retired, its package lists it, Smalltalk classNamed: finds it, a method change finds it and its record names it, its header edit is no rename, and its removal unbinds its defined name, #classRemoved naming it. Meanwhile the class answers its own name to the application, and its metaclass follows it."
	| package name other var changes class var result |
	package := self scratchPackageNamed: 'PMNamed'.
	name := self freshName: 'PMNamed'.
	other := name , 'Elsewhere'.
	changes := self changesDuring: [
		result := PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #category : ''PM'' }' comment: nil newVersion: false methods: { { #class. 'name ^ ''' , other , ''''. #accessing } }) ].
	class := Smalltalk at: name.
	self assert: other equals: class name.
	self assert: other , ' class' equals: class class name.
	self assert: name equals: (Behavior nameOf: class).
	self assert: name , ' class' equals: (Behavior nameOf: class class).
	self should: [ Behavior nameOf: 3 ] raise: InvalidArgument.
	self should: [ Behavior nameOf: class new ] raise: InvalidArgument.
	self assert: { #classDefined. name } equals: { result kind. result className }.
	self assert: { name } equals: (changes collect: [ :each | each className ]) asArray.
	self deny: (PackageManager isRetired: class).
	self assert: 1 equals: (PackageManager versionOf: class).
	self assert: { name } equals: (PackageManager classNamesInPackage: package).
	self assert: (Smalltalk classNamed: name) == class.
	changes := self changesDuring: [ result := PackageManager apply: (MethodSave className: name side: #instance source: 'probe ^ #named' category: #probing epoch: nil) ].
	self assert: { #methodAdded. name } equals: { result kind. result className }.
	self assert: { name } equals: (changes collect: [ :each | each className ]) asArray.
	result := PackageManager apply: (ClassUpdate className: name definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #category : ''PM-Edited'' }' comment: 'edited').
	self assert: { #classChanged. name } equals: { result kind. result className }.
	changes := self changesDuring: [ result := PackageManager apply: (ClassRemoval className: name) ].
	self assert: { #classRemoved. name } equals: { result kind. result className }.
	self assert: { name } equals: (changes collect: [ :each | each className ]) asArray.
	self deny: (Smalltalk includesKey: name).
	self assert: (PackageManager isRetired: class).
	self assert: #packageRemoved equals: (PackageManager apply: (PackageRemoval name: package)) kind
]

{ #category : #tests }
PackageManagerTest >> testTheClassesOfAPackageAreItsBoundClasses [
	"Slice WS-K7 (ADR-021 C.5, C.6): the classes of a package — classNamesInPackage:, and the package removal's check — are read from the global table, no longer by walking Object withAllSubclasses, and are the classes that walk selected: over a package of several classes, one of them with a retired version and one removed, all four still linked, the names of the two bound ones, sorted, as Object withAllSubclasses' selection names them; the removal refused while they are bound, counting them."
	| package alpha beta gamma retired linked walked names var refusal |
	package := self scratchPackageNamed: 'PMSeveral'.
	alpha := self freshName: 'PMAlpha'.
	beta := self freshName: 'PMBeta'.
	gamma := self freshName: 'PMGamma'.
	{ alpha. beta. gamma } do: [ :each |
		PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , each , ', #superclass : #IdentityObject }' comment: nil) ].
	retired := Smalltalk at: beta.
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , beta , ', #superclass : #IdentityObject, #instVars : [ ''b'' ] }' comment: nil newVersion: true methods: #()).
	PackageManager apply: (ClassRemoval className: gamma).
	self assert: (PackageManager isRetired: retired).
	self assert: package equals: retired package.
	linked := Object withAllSubclasses select: [ :each | each package = package ].
	self assert: 4 equals: linked size.
	walked := ((linked select: [ :each | (Smalltalk at: each name ifAbsent: [ nil ]) == each ]) collect: [ :each | each name ]) asArray sorted.
	names := PackageManager classNamesInPackage: package.
	self assert: { alpha. beta } asArray sorted equals: names asArray.
	self assert: walked equals: names asArray.
	refusal := PackageManager apply: (PackageRemoval name: package) ifRefused: [ :each | each ].
	self assert: #refused equals: refusal tag.
	self assert: (refusal text includesSubstring: ' has 2 class(es)').
	PackageManager apply: (ClassRemoval className: alpha).
	PackageManager apply: (ClassRemoval className: beta).
	self assert: (PackageManager classNamesInPackage: package) isEmpty.
	self assert: #packageRemoved equals: (PackageManager apply: (PackageRemoval name: package)) kind
]

{ #category : #support }
PackageManagerTest >> walkedImplementorsOf: aSymbol [
	"What the selector index must answer for aSymbol, found apart from it: the { name. side } of every class bound to its name in the global table whose own method dictionary (includesSelector:), or its metaclass's, holds aSymbol, in the index's order (the name, the instance side first)."
	| pairs absent |
	pairs := OrderedCollection new.
	absent := [ nil ].
	Smalltalk keys do: [ :key |
		| value |
		value := Smalltalk at: key ifAbsent: absent.
		(value notNil and: [ value isClass and: [ value name == key ] ]) ifTrue: [
			(value includesSelector: aSymbol) ifTrue: [ pairs add: (Array with: key with: #instance) ].
			(value class includesSelector: aSymbol) ifTrue: [ pairs add: (Array with: key with: #class) ] ] ].
	^ pairs asArray sorted: [ :a :b |
		(a at: 1) asString < (b at: 1) asString or: [ (a at: 1) == (b at: 1) and: [ (a at: 2) == #instance ] ] ]
]

{ #category : #tests }
PackageManagerTest >> testTheSelectorIndexIsMaintainedAtEveryChangeOfTheManager [
	"ADR-022 J row 7 (slice WS-E9.1): implementorsOf: answers, from the manager's selector index, the classes bound to their names that define a selector themselves, the instance side and the class side apart — what a walk of the global table finds —, as read-only values; a selector nothing defines has no implementor. Every change the manager applies — a method saved and removed on either side, a class defined with methods on both sides, its new version with another, a header change, the class removed — is entered in place, the index never walked again (selectorIndexBuilds unchanged) and every answer exact. Every change of the test goes through the manager, so that the index is exact behind it and a soak's later seeds walk nothing: a change behind the manager's back, which the next query's walk finds, is ToolSessionTest's (testTheImplementorsAreExactAfterEveryInstallationAndRemoval), outside the gates' soak."
	| name builds var package answer |
	name := self freshName: 'PMIndexed'.
	package := nil.
	self assert: (self walkedImplementorsOf: #printOn:) equals: (PackageManager implementorsOf: #printOn:) asArray.
	self assert: (self walkedImplementorsOf: #new) equals: (PackageManager implementorsOf: #new) asArray.
	answer := PackageManager implementorsOf: #printOn:.
	self assert: answer isReadOnly.
	self assert: (answer allSatisfy: [ :each | each isReadOnly and: [ each size = 2 ] ]).
	self assert: (answer includes: { #PackageManager. #instance }).
	self assert: ((PackageManager implementorsOf: #new) includes: { #OrderedCollection. #class }).
	self assert: #() asArray equals: (PackageManager implementorsOf: #pmIndexNoSuchSelectorAnywhere) asArray.
	self should: [ PackageManager implementorsOf: 'printOn:' ] raise: InvalidArgument.
	builds := PackageManager selectorIndexBuilds.
	[ PackageManager apply: (MethodSave behavior: PackageManagerFixture source: 'pmIndexProbe ^ #instance' category: #probing).
	PackageManager apply: (MethodSave behavior: PackageManagerFixture class source: 'pmIndexProbe ^ #class' category: #probing).
	self assert: { #(#PackageManagerFixture #instance) asArray. #(#PackageManagerFixture #class) asArray } equals: (PackageManager implementorsOf: #pmIndexProbe) asArray.
	PackageManager apply: (MethodRemoval behavior: PackageManagerFixture selector: #pmIndexProbe).
	self assert: { #(#PackageManagerFixture #class) asArray } equals: (PackageManager implementorsOf: #pmIndexProbe) asArray.
	PackageManager apply: (MethodRemoval behavior: PackageManagerFixture class selector: #pmIndexProbe).
	self assert: #() asArray equals: (PackageManager implementorsOf: #pmIndexProbe) asArray.
	package := self scratchPackageNamed: 'PMIndex'.
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject }' comment: nil newVersion: false methods: { { #instance. 'pmIndexProbe ^ 1'. #probing }. { #class. 'pmIndexMade ^ self new'. #probing } }).
	self assert: { { name. #instance } } equals: (PackageManager implementorsOf: #pmIndexProbe) asArray.
	self assert: { { name. #class } } equals: (PackageManager implementorsOf: #pmIndexMade) asArray.
	PackageManager apply: (ClassSave package: package definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''a'' ] }' comment: nil newVersion: true methods: { { #instance. 'pmIndexOther ^ a'. #probing } }).
	self assert: { { name. #instance } } equals: (PackageManager implementorsOf: #pmIndexProbe) asArray.
	self assert: { { name. #instance } } equals: (PackageManager implementorsOf: #pmIndexOther) asArray.
	self assert: #classChanged equals: (PackageManager apply: (ClassUpdate className: name definition: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ''a'' ] }' comment: 'changed')) kind.
	self assert: { { name. #class } } equals: (PackageManager implementorsOf: #pmIndexMade) asArray.
	PackageManager apply: (ClassRemoval className: name).
	self assert: #() asArray equals: (PackageManager implementorsOf: #pmIndexProbe) asArray.
	self assert: #() asArray equals: (PackageManager implementorsOf: #pmIndexMade) asArray.
	self assert: builds = PackageManager selectorIndexBuilds description: 'a change of the manager walked the image again'.
	self assert: (self walkedImplementorsOf: #pmIndexProbe) equals: (PackageManager implementorsOf: #pmIndexProbe) asArray ]
		ensure: [
			{ PackageManagerFixture. PackageManagerFixture class } do: [ :each |
				(each includesSelector: #pmIndexProbe) ifTrue: [ PackageManager apply: (MethodRemoval behavior: each selector: #pmIndexProbe) ifRefused: [ :refusal | nil ] ] ].
			(Smalltalk includesKey: name) ifTrue: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ] ].
			package isNil ifFalse: [ PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ] ]
]

{ #category : #tests }
PackageManagerTest >> testTheRetiredIndexIsMaintainedAtEveryChangeOfTheManager [
	"Slice WS-K46 (ADR-021 C.5's amendment, C.6): classesOfPackage: answers a package's { held. live. retired } — whether the registry holds it, its classes bound to their names with their versions, and its retired versions' rows { class. name. superclass. kind. category. version. identityHash }, as read-only values — from the retired index; packageCensus counts the package's live classes and retired versions. A definition, two new versions, a header change and a removal, the manager's changes all, are entered in place: each retired class's row read when it was retired and never again (retiredRowsRead: three), the index never walked again (retiredIndexBuilds unchanged). The retired classes stay linked under their superclass (C.5: reachable, unbound). Every change of the test goes through the manager, so that a soak's later seeds walk nothing; a change behind the manager's back, which the next listing's walk finds, is ToolSessionTest's (testAListingVisitsTheLiveClassesAloneHoweverManyRetiredVersions)."
	| package name header var answer var builds var reads var first var second var third var retired var census |
	package := self scratchPackageNamed: 'PMRetired'.
	name := self freshName: 'PMRetiredThing'.
	header := [ :vars | 'Class { #name : #' , name , ', #superclass : #IdentityObject, #instVars : [ ' , vars , ' ], #category : ''PMRetired'' }' ].
	[ answer := PackageManager classesOfPackage: package.
	self assert: { true. #() asArray. #() asArray } equals: answer.
	self assert: (answer isReadOnly and: [ (answer at: 2) isReadOnly and: [ (answer at: 3) isReadOnly ] ]).
	builds := PackageManager retiredIndexBuilds.
	reads := PackageManager retiredRowsRead.
	PackageManager apply: (ClassSave package: package definition: (header value: '''a''') comment: nil newVersion: false methods: #()).
	first := Smalltalk at: name.
	self assert: { true. { { first. 1 } }. #() asArray } equals: (PackageManager classesOfPackage: package).
	PackageManager apply: (ClassSave package: package definition: (header value: '''a'', ''b''') comment: nil newVersion: true methods: #()).
	second := Smalltalk at: name.
	PackageManager apply: (ClassSave package: package definition: (header value: '''a'', ''b'', ''c''') comment: nil newVersion: true methods: #()).
	third := Smalltalk at: name.
	self assert: #classChanged equals: (PackageManager apply: (ClassUpdate className: name definition: (header value: '''a'', ''b'', ''c''') comment: 'changed')) kind.
	answer := PackageManager classesOfPackage: package.
	self assert: { { third. 3 } } equals: (answer at: 2) asArray.
	retired := answer at: 3.
	self assert: { { first. name. IdentityObject. #identity. #PMRetired. 1. first identityHash }. { second. name. IdentityObject. #identity. #PMRetired. 2. second identityHash } } equals: retired asArray.
	self assert: (retired allSatisfy: [ :each | each isReadOnly ]).
	PackageManager apply: (ClassRemoval className: name).
	answer := PackageManager classesOfPackage: package.
	self assert: #() asArray equals: (answer at: 2) asArray.
	self assert: #(1 2 3) asArray equals: ((answer at: 3) collect: [ :each | each at: 6 ]) asArray.
	self assert: (((answer at: 3) collect: [ :each | each first ]) asArray allSatisfy: [ :each | each == first or: [ each == second or: [ each == third ] ] ]).
	census := PackageManager packageCensus detect: [ :each | each first == package ].
	self assert: { package. 0. 3. true } equals: census.
	self assert: builds = PackageManager retiredIndexBuilds description: 'a change of the manager walked the image again'.
	"Three rows read, one a retirement; the listings and the census read none (the review of slice WS-K46)."
	self assert: reads + 3 equals: PackageManager retiredRowsRead.
	self assert: ({ first. second. third } allSatisfy: [ :each | (Behavior subclassesOf: IdentityObject) anySatisfy: [ :one | one == each ] ]).
	self assert: ({ first. second. third } allSatisfy: [ :each | PackageManager isRetired: each ]) ]
		ensure: [
			(Smalltalk includesKey: name) ifTrue: [ PackageManager apply: (ClassRemoval className: name) ifRefused: [ :refusal | nil ] ].
			PackageManager apply: (PackageRemoval name: package) ifRefused: [ :refusal | nil ] ]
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
	self assert: #(#System) asArray equals: (PackageDefinition name: #X requires: #(#System) comment: 'c') requires.
	self assert: (PackageDefinition name: 'X') name == #X.
	self assert: (ClassSave package: #X definition: 'Class { }' comment: nil newVersion: true methods: { { #instance. 'foo ^ 1'. #accessing } }) newVersion.
	self assert: #(#instance 'foo ^ 1' #accessing) asArray equals: (ClassSave package: #X definition: 'Class { }' comment: nil newVersion: true methods: { { #instance. 'foo ^ 1'. #accessing } }) methods first.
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
	self assert: #(#probe) asArray equals: refused properties.
	self assert: refused properties isReadOnly.
	self assert: #(#compileFailed #stale #refused #unavailable #notFound) equals: CodeChangeRefusal tags.
	self should: [ CodeChangeRefusal tag: #whatever text: 'x' ] raise: InvalidArgument.
	self should: [ MethodSave className: #X side: #nowhere source: 'x' category: nil epoch: nil ] raise: InvalidArgument.
	self should: [ MethodRemoval className: #X side: #instance selector: 'notASymbol' ] raise: InvalidArgument.
	self should: [ PackageDefinition name: 3 ] raise: InvalidArgument.
	self should: [ ClassSave package: #X definition: 'Class { }' comment: nil newVersion: false methods: { { #nowhere. 'foo ^ 1'. nil } } ] raise: InvalidArgument.
	self should: [ ClassSave package: #X definition: 'Class { }' comment: nil newVersion: false methods: { { #instance. 42. nil } } ] raise: InvalidArgument.
	self should: [ PackageManager apply: 'MethodSave' ifRefused: [ :each | each ] ] raise: InvalidArgument
]
