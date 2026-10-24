"I am the one writer of compound code modification (ADR-014 §5's third system service; ADR-017 J;
ADR-021 C.1, slice WS-C8.1): on my class side the façade and the sealed reference of the service
actor, on my instance side its behaviour — the package registry and the application of code
changes. The boot phase spawns me (class-side initialize: a named actor with a bounded mailbox
that admits by waiting, Companion §3.2) and the image carries me idle (ADR-017 H).

The one-writer rule. Every compound change the tools make — the browser's code.* operations
(WS-E8), the class definitions and new versions of WS-C8.2 — reaches the image as one request,
PackageManager apply: aCodeChange, where CodeChange is the value hierarchy MethodSave,
MethodRemoval, PackageDefinition, PackageRemoval (applied by this slice) and ClassSave,
ClassUpdate, ClassRemoval (declared now, applied by WS-C8.2: until then I answer them with the
refusal unavailable). My turn is the structured-op lock of ADR-011: one writer, non-reentrant
turns in acceptance order (§13.1, §15.3), so two tools' compound changes never interleave — the
second request's compile begins only after the first request's install and notification have
completed. The primitives themselves stay individually atomic synchronization boundaries (§28.3:
each advances the code-modification epoch under its own publication), so a direct Behavior >>
addSelector:withMethod: or removeSelector: from application code — the tests' fixtures use them —
stays legal and safe outside me; I serialise compound changes, and every change I apply is
published to SystemChangeNotifier exactly as the direct path publishes it (#methodAdded,
#methodChanged, #methodRemoved from addSelector:withMethod: and removeSelector:; #packageDefined
and #packageRemoved from my registry, ADR-021 C.7).

One method save, end to end (C.2): in my turn (1) Compiler compile: source in: C classified: cat
answers the verified, uninstalled method or signals CompilationError — the reply is the refusal
compileFailed and nothing changed; (2) the staleness check: a save that names the epoch its
requester read the method at is refused as stale when the method changed since — when
SystemChangeNotifier lastChangeEpochOf:side:selector: answers a later epoch, which covers every
change announced before my question, mine and the direct path's alike (a cheap optimistic check,
ADR-021 C.2's stream default; the refusal carries that epoch, with which a second save overwrites
deliberately); (3) the protected selectors of a value class are refused by the install primitive
before effect (ProtectedSemanticsError, §28.3, §1.10) and answered as refused, with the error's
class as the reason and the selector as the property; (4) C addSelector: selector withMethod:
method installs and publishes the change record with the epoch after the change; (5) the reply is
a CodeChangeResult — kind, className, side, selector, category, epoch, warnings (empty until the
in-image compiler answers them, WS-B6.3). The browser's code.save and code.removeMethod (ToolSession,
WS-E8.1) are one request each. A removal is removeSelector: and #methodRemoved; a
package definition joins my registry and publishes #packageDefined (a name already defined or an
unknown requirement is refused); a package removal refuses a package with classes or one another
package requires, publishes #packageRemoved otherwise. Every refusal leaves the image as it was
(D.2). apply: answers the result or signals CodeChangeRefused with the refusal value;
apply:ifRefused: answers the result or the value of its block with the CodeChangeRefusal
(compileFailed, stale, refused, unavailable, notFound) — the web tools map it onto their error
tags. Inside a transaction a request to me is a service request, refused before effect with
TransactionEffectError (ADR-019 H.4): the send itself is refused, so nothing is compiled either.
A request from one of my own turns cannot complete (§15.9.1) and is refused with an Error before
it is sent.

The package registry (C.1, C.6): the packages the image was built from — from Smalltalk packages,
the Package values WS-B7.1 lowers from the manifests, when the image answers them, else one
PackageDefinition record per package name the classes answer (ClassDescription >> package),
copied into my own dictionary in my init turn at boot — and the packages defined at run time (the
policies of code written in the image are #immutable, ADR-012, ADR-014). packageNames,
packageNamed: and includesPackage: are requests that answer values (a read-only Array of Symbols,
the record, a Boolean), appliedCount how many changes I have applied. I load no parcel (the
staged-conformance statement, ADR-021 A.2: parcels are M10's).

My turns pass two checkpoints a test may constrain (ADR-011 A.1): #packageManagerApplying at the
start of every apply: turn and #packageManagerCompiled between a save's compile and its install,
under my actor's name as the role ('PackageManager')."
Class {
	#name : #PackageManager,
	#superclass : #IdentityObject,
	#instVars : [ 'packages', 'applied' ],
	#classVars : [ 'Service' ],
	#category : 'System'
}

{ #category : #'class initialization' }
PackageManager class >> initialize [
	"Boot phase (ADR-014 §1, §5; ADR-017 J; ADR-021 C.1): spawn the service and bind its
	reference, a constant the boot phase seals. The init turn builds the package registry."
	Service := (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'PackageManager';
			capacity: self mailboxCapacity;
			admission: #wait ])) reference
]

{ #category : #constants }
PackageManager class >> mailboxCapacity [
	"How many accepted requests may wait for their turn before a requesting process waits for room."
	^ 1024
]

{ #category : #accessing }
PackageManager class >> service [
	"The ActorReference of the service, or nil before the boot phase spawned it."
	^ Service
]

{ #category : #testing }
PackageManager class >> isActive [
	"Whether requests reach the service: it exists and the caller is not one of its turns."
	^ Service notNil and: [ Actor current ~~ Service ]
]

{ #category : #applying }
PackageManager class >> apply: aCodeChange [
	"Apply aCodeChange — a MethodSave, MethodRemoval, PackageDefinition, PackageRemoval,
	ClassSave, ClassUpdate or ClassRemoval value — in the manager's turn and answer its
	CodeChangeResult, or signal CodeChangeRefused carrying the CodeChangeRefusal when nothing
	was changed (ADR-021 C.1, C.2). Refused before effect inside a transaction
	(TransactionEffectError, ADR-019 H.4); InvalidArgument for anything but a CodeChange."
	^ self apply: aCodeChange ifRefused: [ :refusal | CodeChangeRefused signalFor: refusal ]
]

{ #category : #applying }
PackageManager class >> apply: aCodeChange ifRefused: aBlock [
	"As apply:, answering the value of aBlock with the CodeChangeRefusal (its tag one of
	compileFailed, stale, refused, unavailable, notFound) instead of signalling it."
	| reply |
	(aCodeChange isKindOf: CodeChange) ifFalse: [ ^ InvalidArgument signal: 'PackageManager apply: takes a CodeChange value: a MethodSave, MethodRemoval, PackageDefinition, PackageRemoval, ClassSave, ClassUpdate or ClassRemoval' ].
	reply := self request: #apply: with: aCodeChange.
	reply isRefusal ifTrue: [ ^ aBlock value: reply ].
	^ reply
]

{ #category : #'accessing packages' }
PackageManager class >> packageNames [
	"The names of the packages the registry holds, sorted, as a read-only Array of Symbols (a request)."
	^ self request: #packageNames
]

{ #category : #'accessing packages' }
PackageManager class >> packageNamed: aSymbol [
	"The registry's record of the package aSymbol names — a Package value lowered from its
	manifest, or the PackageDefinition it was defined or recorded with — or nil (a request)."
	^ self request: #packageNamed: with: aSymbol asSymbol
]

{ #category : #'accessing packages' }
PackageManager class >> includesPackage: aSymbol [
	"Whether the registry holds a package named aSymbol (a request)."
	^ self request: #includesPackage: with: aSymbol asSymbol
]

{ #category : #accessing }
PackageManager class >> appliedCount [
	"How many changes the manager has applied since it was spawned (a request)."
	^ self request: #applied
]

{ #category : #private }
PackageManager class >> request: aSymbol [
	"The reply of the request aSymbol to the service (§15.5)."
	^ self request: aSymbol withArguments: #()
]

{ #category : #private }
PackageManager class >> request: aSymbol with: anObject [
	^ self request: aSymbol withArguments: (Array with: anObject)
]

{ #category : #private }
PackageManager class >> request: aSymbol withArguments: anArray [
	"Send the request and wait for its reply, which the turn answers as a value. An Error before
	the boot phase spawned the service, or from one of the service's own turns (a request to its
	own actor cannot complete, §15.9.1); inside a transaction the send is refused before effect
	(TransactionEffectError, ADR-019 H.4)."
	Service isNil ifTrue: [ ^ self error: 'the PackageManager service does not exist before the boot phase spawned it' ].
	Actor current == Service ifTrue: [ ^ self error: 'a request to PackageManager from one of its own turns cannot complete (§15.9.1): apply the change from another process' ].
	^ (Service request: aSymbol withArguments: anArray) value
]

{ #category : #initialization }
PackageManager >> initialize [
	"The init turn (ADR-017 E.1): an empty registry filled with the packages the image was built
	from, nothing applied."
	packages := Dictionary new.
	applied := 0.
	self bootPackageRecords do: [ :each | packages at: each name put: each ]
]

{ #category : #private }
PackageManager >> bootPackageRecords [
	"The packages the image was built from (ADR-021 C.1): the Package values WS-B7.1 lowers from
	the manifests to Smalltalk packages when the image answers them, else one PackageDefinition
	per package name the classes answer (ClassDescription >> package)."
	| names |
	(Smalltalk respondsTo: #packages) ifTrue: [ ^ Smalltalk packages ].
	names := Set new.
	Smalltalk allClasses do: [ :each | each package ifNotNil: [ :name | names add: name ] ].
	^ names collect: [ :each | PackageDefinition name: each ]
]

{ #category : #applying }
PackageManager >> apply: aCodeChange [
	"A turn of the service: apply aCodeChange and answer a CodeChangeResult, or a
	CodeChangeRefusal when nothing changed — a CompilationError is compileFailed, a KeyNotFound
	notFound, any other Error (ProtectedSemanticsError, BoundaryViolation, InvalidArgument, ...)
	refused with its class as the reason. Each primitive is atomic, so a refusal leaves the image
	as it was."
	Checkpoint reach: #packageManagerApplying.
	^ [ aCodeChange applyIn: self ]
		on: CompilationError do: [ :e | e return: (CodeChangeRefusal tag: #compileFailed text: e messageText asString) ]
		on: Error do: [ :e | e return: (self refusalFor: e concerning: nil) ]
]

{ #category : #applying }
PackageManager >> applyMethodSave: aMethodSave [
	"ADR-021 C.2's sequence: compile, the staleness check, install (the protected selectors
	refused by the primitive), the notification (addSelector:withMethod:'s), the reply."
	| behavior method selector kind epoch |
	behavior := self behaviorNamed: aMethodSave className side: aMethodSave side.
	behavior isNil ifTrue: [ ^ self noClassNamed: aMethodSave className ].
	method := Compiler compile: aMethodSave source in: behavior classified: (self categorySymbolOf: aMethodSave category).
	Checkpoint reach: #packageManagerCompiled.
	selector := method selector.
	(self staleRefusalFor: aMethodSave selector: selector) ifNotNil: [ :refusal | ^ refusal ].
	kind := (behavior includesSelector: selector) ifTrue: [ #methodChanged ] ifFalse: [ #methodAdded ].
	[ behavior addSelector: selector withMethod: method ]
		on: Error
		do: [ :e | ^ self refusalFor: e concerning: selector ].
	epoch := RuntimeDiagnostics codeModificationEpoch.
	applied := applied + 1.
	^ CodeChangeResult
		kind: kind
		className: aMethodSave className
		side: aMethodSave side
		selector: selector
		category: method category
		epoch: epoch
		warnings: #()
]

{ #category : #applying }
PackageManager >> applyMethodRemoval: aMethodRemoval [
	"ADR-021 C.2: removeSelector: removes the method and publishes #methodRemoved; a selector the
	side does not define is notFound."
	| behavior epoch |
	behavior := self behaviorNamed: aMethodRemoval className side: aMethodRemoval side.
	behavior isNil ifTrue: [ ^ self noClassNamed: aMethodRemoval className ].
	(behavior includesSelector: aMethodRemoval selector)
		ifFalse: [ ^ CodeChangeRefusal tag: #notFound text: behavior name, ' does not define ', aMethodRemoval selector printString ].
	[ behavior removeSelector: aMethodRemoval selector ]
		on: Error
		do: [ :e | ^ self refusalFor: e concerning: aMethodRemoval selector ].
	epoch := RuntimeDiagnostics codeModificationEpoch.
	applied := applied + 1.
	^ CodeChangeResult
		kind: #methodRemoved
		className: aMethodRemoval className
		side: aMethodRemoval side
		selector: aMethodRemoval selector
		category: nil
		epoch: epoch
		warnings: #()
]

{ #category : #applying }
PackageManager >> applyPackageDefinition: aPackageDefinition [
	"ADR-021 C.6: the definition joins the registry and #packageDefined is published; a name
	already defined or a requirement the registry does not know is refused."
	| name |
	name := aPackageDefinition name.
	(packages includesKey: name)
		ifTrue: [ ^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' is already defined' ].
	aPackageDefinition requires do: [ :each |
		(packages includesKey: each)
			ifFalse: [ ^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' requires the unknown package ', each printString ] ].
	packages at: name put: aPackageDefinition.
	applied := applied + 1.
	^ self publish: #packageDefined for: name
]

{ #category : #applying }
PackageManager >> applyPackageRemoval: aPackageRemoval [
	"ADR-021 C.6: a package with classes in the image, or one another package requires, is
	refused; an unknown one is notFound; otherwise the record leaves the registry and
	#packageRemoved is published."
	| name classes dependants |
	name := aPackageRemoval name.
	(packages includesKey: name)
		ifFalse: [ ^ CodeChangeRefusal tag: #notFound text: 'no package named ', name printString ].
	classes := self classesInPackage: name.
	classes isEmpty
		ifFalse: [ ^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' has ', classes size printString, ' class(es); remove them first' ].
	dependants := packages values select: [ :each | each requires includes: name ].
	dependants isEmpty
		ifFalse: [ ^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' is required by ', (dependants collect: [ :each | each name ]) asArray sorted printString ].
	packages removeKey: name.
	applied := applied + 1.
	^ self publish: #packageRemoved for: name
]

{ #category : #applying }
PackageManager >> applyClassSave: aClassSave [
	"ADR-021 C.3, C.5: applied by slice WS-C8.2 over WS-A11.1's primitives; unavailable until then."
	^ self unavailable: 'class definition'
]

{ #category : #applying }
PackageManager >> applyClassUpdate: aClassUpdate [
	"ADR-021 C.4: applied by slice WS-C8.2 after the classifier; unavailable until then."
	^ self unavailable: 'a class header change'
]

{ #category : #applying }
PackageManager >> applyClassRemoval: aClassRemoval [
	"ADR-021 C.6: applied by slice WS-C8.2 over Smalltalk removeKey:; unavailable until then."
	^ self unavailable: 'class removal'
]

{ #category : #'accessing packages' }
PackageManager >> packageNames [
	"A request: the registry's names, sorted, as a read-only Array of Symbols."
	^ packages keys asArray sorted asReadOnlyCopy
]

{ #category : #'accessing packages' }
PackageManager >> packageNamed: aSymbol [
	"A request: the record of the package aSymbol names, or nil."
	^ packages at: aSymbol ifAbsent: [ nil ]
]

{ #category : #'accessing packages' }
PackageManager >> includesPackage: aSymbol [
	"A request: whether the registry holds aSymbol."
	^ packages includesKey: aSymbol
]

{ #category : #accessing }
PackageManager >> applied [
	"A request: how many changes have been applied."
	^ applied
]

{ #category : #private }
PackageManager >> behaviorNamed: aName side: aSide [
	"The class aName names, or its metaclass for the side #class; nil when no class has the name."
	| class |
	class := Smalltalk classNamed: aName.
	class isNil ifTrue: [ ^ nil ].
	^ aSide == #class ifTrue: [ class class ] ifFalse: [ class ]
]

{ #category : #private }
PackageManager >> categorySymbolOf: aCategoryOrNil [
	^ aCategoryOrNil isNil ifTrue: [ nil ] ifFalse: [ aCategoryOrNil asSymbol ]
]

{ #category : #private }
PackageManager >> noClassNamed: aName [
	^ CodeChangeRefusal tag: #notFound text: 'no class named ', aName printString
]

{ #category : #private }
PackageManager >> unavailable: aString [
	^ CodeChangeRefusal tag: #unavailable text: aString, ' through PackageManager arrives with slice WS-C8.2 (ADR-021 C.3-C.6)'
]

{ #category : #private }
PackageManager >> refusalFor: anError concerning: aSelectorOrNil [
	"The refusal for an Error the application of a change signalled: notFound for a KeyNotFound;
	otherwise refused, with the error's class name as the reason, its class and message as the
	text, and aSelectorOrNil — the method whose install or removal was refused — as the property."
	| message text |
	message := anError messageText asString.
	text := message = anError description asString
		ifTrue: [ message ]
		ifFalse: [ anError class name asString, ': ', message ].
	(anError isKindOf: KeyNotFound) ifTrue: [ ^ CodeChangeRefusal tag: #notFound text: text ].
	^ CodeChangeRefusal
		tag: #refused
		text: text
		reason: anError class name asSymbol
		properties: (aSelectorOrNil isNil ifTrue: [ nil ] ifFalse: [ { aSelectorOrNil } ])
]

{ #category : #private }
PackageManager >> staleRefusalFor: aMethodSave selector: aSelector [
	"The stale refusal when aMethodSave names an epoch and the method changed after it — the epoch
	of its last change, which SystemChangeNotifier answers for every change announced before the
	question, is later; nil otherwise (ADR-021 C.2's optimistic check)."
	| changed |
	aMethodSave epoch isNil ifTrue: [ ^ nil ].
	changed := SystemChangeNotifier lastChangeEpochOf: aMethodSave className side: aMethodSave side selector: aSelector.
	(changed notNil and: [ changed > aMethodSave epoch ]) ifFalse: [ ^ nil ].
	^ CodeChangeRefusal
		stale: aMethodSave className asString, (aMethodSave isClassSide ifTrue: [ ' class' ] ifFalse: [ '' ]), ' >> ', aSelector printString, ' changed at epoch ', changed printString, ', after the epoch ', aMethodSave epoch printString, ' this save read it at'
		epoch: changed
]

{ #category : #private }
PackageManager >> classesInPackage: aName [
	"The classes of the image whose package is aName, as an owned Array."
	^ Smalltalk allClasses select: [ :each | each package = aName ]
]

{ #category : #private }
PackageManager >> publish: aKind for: aName [
	"Publish the change of the package aName as aKind (ADR-021 C.7) and answer its result; the
	epoch is the code-modification epoch read now, as SystemChange kind:named: reads it."
	| change |
	change := SystemChangeNotifier notify: (SystemChange kind: aKind named: aName).
	^ CodeChangeResult kind: aKind named: aName epoch: change epoch
]

{ #category : #printing }
PackageManager >> printOn: aStream [
	aStream nextPutAll: 'a PackageManager('; print: packages size; nextPutAll: ' packages, '; print: applied; nextPutAll: ' applied)'
]
