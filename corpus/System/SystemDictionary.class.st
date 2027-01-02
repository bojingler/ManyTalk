"I am the class of the global Smalltalk, the dictionary of global bindings (classes and the
well-known globals Processor, Transcript, Smalltalk). Bindings are runtime metadata (spec §4.9)
shared by every process, and every one of them is sealed (ADR-014): bootstrapSeal seals the
bindings of the boot phase and at:put: seals what it binds, so an assignment to a global in a
method or a doit fails with ImmutableError and reads are plain loads of a constant. at:put: is
the synchronised binding-modification protocol of §1.10 and §28.3 and the one way to rebind a
name: it binds a new global or rebinds an existing one without altering the objects bound
before, validates the value for repeated sharing (BoundaryViolation, ADR-011 E.3), advances the
code-modification epoch and is forbidden inside a transaction (TransactionEffectError). Mutable
system state is therefore a var class variable or lives behind a service, never in a global.
bindingAt: answers the binding object of a global — what a compiled method's literal frame holds
(ADR-021 B.2) — and removeKey: removes a name: the primitive method privateRemoveKey: (slice
WS-A11.1, named primRemoveKey: until WS-MV1) takes the entry out under at:put:'s publication
protocol with the epoch advanced, leaving the binding object its value for the code that holds it
(§28.6.6; ADR-021 C.3), and removeKey: (slice WS-C8.2) announces the removal — #classRemoved for
a class, #globalBound otherwise —, as at:put: announces a binding. PackageManager's ClassRemoval
unbinds a class through it. Since slice WS-MV1 (ADR-035 K.2, J.9: every code change announces
itself) the primitives' own selectors primAt:put: and primRemoveKey: announce as at:put: and
removeKey: do, which now delegate to them; the primitive methods privateAt:put: and
privateRemoveKey: announce nothing, and the notifier counts what they change as a gap.

Since slice WS-K76 (the size audit's F7, F17) no lookup or walk of mine grows faster than the
image: the globals table is sorted by name, and every lookup (at:, at:ifAbsent:, includesKey:,
bindingAt:) is a binary search of it, at:ifAbsent: one search (primAt:ifAbsent:); boundClasses
answers the classes bound to their own names in one pass, the walk the tools made with a lookup a
global; allClasses answers the runtime's list of the linked classes sorted by name, kept per
code-modification epoch, and classNamed: of a name no global binds searches that list
(linkedClassNamed:) where it walked every class. Each key is the interned Symbol of its name, one
key a name (the slice's review): at:put: binds a completed Symbol made by Symbol basicNew: as the
interned Symbol it is == to, and refuses one not completed, whose bytes could still change.

Since slice WS-B7.1 (ADR-021 C.1) I also carry the package records: Packages is a read-only
Array of Package values, one per manifest of the corpus in load order, bound by the image builder
before the boot phase and sealed by bootstrapSeal like every other constant; packages answers it,
packageNamed: finds one. The boot phase (bootstrapClasses) runs each class's generated
initializeDeclaredBindings — the facilities of its class-side bindings declared local, dynamic or
once (ADR-021 F.1) — before its class-side initialize.

An application's build (manytalk build --project; ADR-035 B.7, the administrator's decision D119
question 5 (a); slice WS-AP1) runs bootstrapExcept: instead of bootstrap: the same steps over the
kernel's classes alone, found by a walk of the hierarchy that stops at the application's classes,
compared by identity, so that no message is sent to one in the privileged boot process; the
build's load step initialises them afterwards in ordinary processes. Since slice WS-K94 (the size
audit's F22) the walk looks each class it visits up by its name in a dictionary of the
application's classes, where it scanned them all at each visit: an application of 4 000 classes
boots where it exhausted the step budget.

A facility of the system, I am my own deep copy (deepCopyInto:, deepCopiesBySnapshot; D180)."
Class {
	#name : #SystemDictionary,
	#superclass : #IdentityObject,
	#classVars : [ 'Packages' ],
	#category : 'System'
}

{ #category : #accessing }
SystemDictionary >> at: aSymbol [
	^ self at: aSymbol ifAbsent: [ KeyNotFound signalFor: aSymbol ]
]

{ #category : #accessing }
SystemDictionary >> at: aSymbol ifAbsent: aBlock [
	"The value bound to aSymbol, or the value of aBlock when aSymbol is not bound or is no Symbol:
	one lookup (primAt:ifAbsent:; slice WS-K76, where includesKey: and primAt: looked it up twice)."
	^ self primAt: aSymbol ifAbsent: aBlock
]

{ #category : #private }
SystemDictionary >> primAt: aSymbol ifAbsent: aBlock [
	"at:ifAbsent:'s lookup (slice WS-K76): the globalAt primitive of primAt:, a binary search of
	the globals table, which is sorted by name; it fails for a name no global binds and for an
	argument that is no Symbol, and I answer the value of aBlock."
	<primitive: #globalAt>
	^ aBlock value
]

{ #category : #accessing }
SystemDictionary >> at: aSymbol put: anObject [
	"Bind aSymbol to anObject, creating the binding when needed (§1.10): code modification
	(§28.3, ADR-014 §3) — the binding is left sealed and the code-modification epoch advances.
	Signals TransactionEffectError inside a transaction and BoundaryViolation for a value that
	may not be shared (ADR-011 E.3), before any effect. Once bound, the change is announced to
	SystemChangeNotifier as #globalBound (ADR-017 J): primAt:put:. Answers anObject."
	^ self primAt: aSymbol put: anObject
]

{ #category : #private }
SystemDictionary >> primAt: aSymbol put: anObject [
	"Bind aSymbol to anObject (privateAt:put:, the binding-modification primitive) and announce
	the binding to SystemChangeNotifier as #globalBound — since slice WS-MV1 the primitive's own
	selector announces (ADR-035 K.2, J.9). Answers anObject. Since slice WS-MV3b (ADR-035 K.4
	item 6) a workspace's evaluation or test run is refused with CodeChangeConflict, before any
	effect, when the name's latest change — or, for a name bound to a class, the latest change of
	one of its methods — was another writer's (SystemChangeNotifier
	conflictOfEvaluationForName:methods:)."
	(SystemChangeNotifier conflictOfEvaluationForName: aSymbol methods: ((self includesKey: aSymbol) and: [ (Behavior isClass: (self primAt: aSymbol)) ])) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	SystemChangeNotifier changing: 1 during: [ | before |
		before := RuntimeDiagnostics codeModificationEpoch.
		self privateAt: aSymbol put: anObject.
		SystemChangeNotifier notify: (SystemChange globalBound: aSymbol since: before) ].
	^ anObject
]

{ #category : #private }
SystemDictionary >> privateAt: aSymbol put: anObject [
	"The binding-modification primitive of at:put:, without the announcement: what primAt:put:
	announces (slice WS-MV1). Since the review's M1 the primitive binds only inside the build's
	load step or for a sender in the code-modifying classes (Behavior isCodeModifyingCaller:);
	sent by anything else, it fails before effect and I announce as primAt:put: does."
	<primitive: #globalAtPut>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primAt: aSymbol put: anObject ].
	^ self error: 'cannot bind ', aSymbol printString
]

{ #category : #accessing }
SystemDictionary >> includesKey: aSymbol [
	<primitive: #globalIncludesKey>
	self primitiveFailed
]

{ #category : #accessing }
SystemDictionary >> keys [
	"The bound names, as an Array of Symbols."
	<primitive: #globalKeys>
	self primitiveFailed
]

{ #category : #accessing }
SystemDictionary >> boundClasses [
	"The classes bound to their own names, as a fresh Array in name order: every global whose value
	is a class of that name — not a retired version, nor a class declared at run time and never
	bound, which no global names (ADR-021 C.5, C.6). One pass over the globals table (slice WS-K76;
	the size audit's F7), where the tools walked Smalltalk keys with a lookup a key."
	<primitive: #globalBoundClasses>
	self primitiveFailed
]

{ #category : #accessing }
SystemDictionary >> classNamed: aSymbol [
	"The class bound to aSymbol; failing that, a class of that name declared at run time
	(ValueClass named:..., which no global names) or a retired version, the first the class
	hierarchy reaches (linkedClassNamed:); nil when there is none."
	| value |
	value := self at: aSymbol ifAbsent: [ nil ].
	(value ~~ nil and: [ (Behavior isClass: value) ]) ifTrue: [ ^ value ].
	^ self linkedClassNamed: aSymbol
]

{ #category : #'accessing classes' }
SystemDictionary >> linkedClassNamed: aSymbol [
	"The first class of Behavior allSubclassesOf: Object, depth first, whose name is aSymbol, or nil:
	since slice WS-K76 (the size audit's F17) a binary search of the runtime's list of the linked
	classes sorted by name, kept per code-modification epoch (allClasses), where every call walked
	every class. The body is that walk, for an argument that is no Symbol."
	<primitive: #linkedClassNamed>
	^ (Behavior allSubclassesOf: Object) detect: [ :each | (Behavior nameOf: each) == aSymbol ] ifNone: [ nil ]
]

{ #category : #'accessing packages' }
SystemDictionary >> packages [
	"The packages the image was built from (ADR-021 C.1): a read-only Array of Package values, one
	per manifest in load order — a package follows what it requires —, bound by the image builder
	before the boot phase and sealed with every other class-side constant (ADR-014 §1). The packages
	defined at run time are PackageManager's registry (ADR-021 C.6), not mine."
	^ Packages
]

{ #category : #'accessing packages' }
SystemDictionary >> packageNamed: aSymbol [
	"The Package record named aSymbol; KeyNotFound when the image has none."
	^ self packageNamed: aSymbol ifAbsent: [ KeyNotFound signalFor: aSymbol ]
]

{ #category : #'accessing packages' }
SystemDictionary >> packageNamed: aSymbol ifAbsent: aBlock [
	"The Package record named aSymbol, or the value of aBlock when the image has none."
	^ Packages detect: [ :each | each name == aSymbol ] ifNone: aBlock
]

{ #category : #'accessing classes' }
SystemDictionary >> allClasses [
	"Every class of the image (not the metaclasses), as an Array sorted by name: Object and
	all its subclasses, including classes declared at run time, which are reachable through
	their superclass's subclasses although no global names them, classes of one name in the
	hierarchy's order. A read of protected metadata; the result is a fresh owned Array. Since
	slice WS-K76 (the size audit's F17) the runtime keeps the sorted list, as class indices, per
	code-modification epoch — every change of the hierarchy or of a name advances it (§28.3) —
	and answers a fresh Array of it, where each call sorted every class by name; the body is
	that sort, for an image the runtime's walk does not expect."
	<primitive: #linkedClassesByName>
	^ (Behavior withAllSubclassesOf: Object) sorted: [ :a :b | (Behavior nameOf: a) <= (Behavior nameOf: b) ]
]

{ #category : #'accessing classes' }
SystemDictionary >> allClassesDo: aBlock [
	"Evaluate aBlock with every class of the image, in name order."
	self allClasses do: aBlock
]

{ #category : #private }
SystemDictionary >> primAt: aSymbol [
	<primitive: #globalAt>
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #printing }
SystemDictionary >> printOn: aStream [
	aStream nextPutAll: 'Smalltalk'
]

{ #category : #bootstrap }
SystemDictionary >> bootstrap [
	"The in-image boot phase (ADR-009). The image builder runs this once after lowering, in the
	privileged boot process whose allocation domain is the image-shared region, and saves the
	image afterwards. Everything allocated here is shared storage that every later process may
	read: the instances declared by #globals get their initialize, classes get their class-side
	initialize, class-side state and global bindings are sealed (ADR-014), and the result is
	checked before the image is written. Keep this small: it runs with privileged allocation
	authority."
	self bootstrapGlobals.
	self bootstrapClasses.
	self bootstrapSeal.
	self bootstrapCheck
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapExcept: applicationClassNames [
	"The boot phase of an application's build (manytalk build --project; ADR-035 B.7, the
	administrator's decision D119 question 5 (a)): bootstrap for the kernel's classes alone.
	applicationClassNames names the classes the application's packages define (Symbols); they are
	found through the globals and compared by identity, and the walk over the hierarchy stops at
	them (kernelClassesUnder:except:into:), so that this privileged process never sends a message
	to an application class: neither its generated initializeDeclaredBindings nor its class-side
	initialize runs here, and its class side is left unsealed. The build's load step, after this
	phase, builds an application class's facilities as classDefine builds a run-time class's
	(ADR-021 C.8 (a′)), sends its class-side initialize in an ordinary process, under ADR-011 E.3
	as a run-time class's, and seals its class side from the host. The globals are sealed here,
	the application's class names among them, as classBind seals a run-time class's name. With
	no application class this is bootstrap's sequence over the same classes in the same order.
	The application's classes are kept by the names they were defined under (Behavior nameOf:,
	which sends the class nothing), so that the walk tests each class it visits with one lookup:
	a scan of them at each visit was O((K + A) × A) for K kernel and A application classes, and an
	application of 4 000 classes exhausted the step budget (the size audit's F22, slice WS-K94).
	An IdentitySet of the classes would send each identityHash, which a class side may define."
	| application kernel |
	application := IdentityDictionary new: applicationClassNames size.
	applicationClassNames do: [ :name |
		| class |
		class := self at: name.
		application at: (Behavior nameOf: class) put: class ].
	kernel := OrderedCollection new.
	self kernelClassesUnder: Object except: application into: kernel.
	self bootstrapGlobals.
	kernel do: [ :class | self bootstrapClass: class ].
	kernel do: [ :class | class privateSealClassSide ].
	self privateSealGlobals.
	self bootstrapCheck
]

{ #category : #bootstrap }
SystemDictionary >> kernelClassesUnder: aClass except: applicationClasses into: aCollection [
	"Add aClass and its subclasses to aCollection, depth first in the order Behavior >>
	withAllSubclasses answers them, leaving out every application class with its subclasses.
	applicationClasses maps each application class's name to the class (bootstrapExcept:): a class
	is one of them when the class its name maps to is the class itself, by identity, told before
	any message is sent to it — the name read by Behavior nameOf:, the lookup a hashed one in the
	dictionary, its cost independent of the number of classes (the size audit's F22, slice
	WS-K94)."
	((applicationClasses at: (Behavior nameOf: aClass) ifAbsent: [ nil ]) == aClass) ifTrue: [ ^ self ].
	aCollection add: aClass.
	(Behavior subclassesOf: aClass) do: [ :each | self kernelClassesUnder: each except: applicationClasses into: aCollection ]
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapGlobals [
	"Initialise the instances the image builder created for the #globals declarations of the
	package manifests. The builder cannot run Smalltalk, so their state is created here, in
	shared storage."
	#(#Processor #Transcript) do: [ :name |
		| global |
		global := self at: name ifAbsent: [ nil ].
		global == nil ifFalse: [ global initialize ] ]
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapClasses [
	"Run, for every class, superclasses first, its generated initializeDeclaredBindings — the
	facilities of the class-side bindings declared local, dynamic or once (ADR-021 F.1) — and then
	the class-side initialize when it defines one: the place for class-side constants and caches,
	which thereby live in shared storage."
	self bootstrapClass: Object.
	(Behavior allSubclassesOf: Object) do: [ :class | self bootstrapClass: class ]
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapClass: aClass [
	"The boot phase's initialisation of one class side: the generated initializeDeclaredBindings
	first (ADR-021 F.1: the boot and classDefine generate it for every class with a local, dynamic
	or once binding of its own to bind, a class-side instance variable's facility per class of the
	hierarchy), then the hand-written class-side initialize (ADR-014 §1), each only when the class's
	own metaclass defines it."
	(Behavior includesSelector: #initializeDeclaredBindings in: (Behavior classOf: aClass)) ifTrue: [ aClass initializeDeclaredBindings ].
	(Behavior includesSelector: #initialize in: (Behavior classOf: aClass)) ifTrue: [ aClass initialize ]
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapSeal [
	"Seal what the boot phase bound (ADR-014 §1, §3; spec §4.9, §28.3). For every class, the
	class variables and class-side instance variables not declared var become constants: an
	ordinary or reflective store into one fails with ImmutableError and leaves the value, a read
	is a plain load. Every global binding — the #globals of the package manifests, the class
	names — becomes read-only, so rebinding one is code modification through at:put:. Runs after
	bootstrapClasses, which binds the class-side constants, and before bootstrapCheck; only the
	boot process may seal."
	(Behavior withAllSubclassesOf: Object) do: [ :class | Behavior privateSealClassSideOf: class ].
	self privateSealGlobals
]

{ #category : #private }
SystemDictionary >> privateSealGlobals [
	"Seal every global binding (ADR-014 §3). Privileged: the boot process only (bootstrapSeal)."
	<primitive: #bindingsSeal>
	^ self error: 'global bindings are sealed by the boot phase only'
]

{ #category : #bootstrap }
SystemDictionary >> bootstrapCheck [
	"Invariants a saved image must satisfy. ADR-021 C.1."
	(self at: #Smalltalk) == self ifFalse: [ self error: 'Smalltalk is not bound to the system dictionary' ].
	((self at: #Transcript) respondsTo: #show:) ifFalse: [ self error: 'Transcript cannot show:' ].
	Packages isNil ifTrue: [ self error: 'the package records are not bound' ]
]

{ #category : #accessing }
SystemDictionary >> bindingAt: aSymbol [
	"The binding object of the global aSymbol (ADR-021 C.3, B.2: the object a compiled method's
	literal frame holds for the global, which at:put: rebinds in place and removeKey: leaves
	alone, §28.6.6) — a read-only { key. value } Array. KeyNotFound for an unbound name."
	<primitive: #globalBinding>
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #accessing }
SystemDictionary >> removeKey: aSymbol [
	"Remove the global aSymbol (ADR-021 C.3, C.6; §28.3, §28.6.6; slice WS-C8.2): the
	binding-modification protocol of at:put: run backwards — the table's entry goes under the
	world stop with the code-modification epoch advanced (privateRemoveKey:), and the binding object
	keeps its value for the compiled code that holds it as a literal, so a removed class stays
	reachable through its instances and the methods that name it, and is collected only when
	nothing does. Once removed, the change is announced to SystemChangeNotifier as #classRemoved
	when the value was a class and as #globalBound otherwise (the global's binding changed: a
	subscriber reads it again and finds the name unbound). Answers the value that was bound.
	KeyNotFound for an unbound name; TransactionEffectError inside a transaction, before effect.
	PackageManager's ClassRemoval is the tools' path, which refuses a class of the kernel's
	packages or one with subclasses first; this façade, like at:put:, is every remover's:
	primRemoveKey:, which announces."
	^ self primRemoveKey: aSymbol
]

{ #category : #private }
SystemDictionary >> primRemoveKey: aSymbol [
	"Remove the global aSymbol (privateRemoveKey:, the primitive method) and announce the removal
	to SystemChangeNotifier — #classRemoved when the value was a class, #globalBound otherwise —:
	since slice WS-MV1 the primitive's own selector announces (ADR-035 K.2, J.9). Answers the
	value that was bound. Since slice WS-MV3b a workspace's evaluation or test run is refused with
	CodeChangeConflict, before any effect, as primAt:put: is."
	(SystemChangeNotifier conflictOfEvaluationForName: aSymbol methods: ((self includesKey: aSymbol) and: [ (Behavior isClass: (self primAt: aSymbol)) ])) ifNotNil: [ :text | ^ CodeChangeConflict signal: text ].
	^ SystemChangeNotifier changing: 1 during: [ | before value |
		before := RuntimeDiagnostics codeModificationEpoch.
		value := self privateRemoveKey: aSymbol.
		SystemChangeNotifier notify: ((Behavior isClass: value)
			ifTrue: [ SystemChange kind: #classRemoved ofClass: value named: aSymbol since: before advances: 1 ]
			ifFalse: [ SystemChange globalBound: aSymbol since: before ]).
		value ]
]

{ #category : #private }
SystemDictionary >> privateRemoveKey: aSymbol [
	"Remove the binding of aSymbol from the table under the publication protocol of at:put:
	(ADR-021 C.3, C.6; §28.3): the entry goes, the code-modification epoch advances, and the
	binding object keeps its value for the compiled code that holds it as a literal (§28.6.6) — a
	removed class stays reachable through its instances and the methods that name it. Answers the
	value that was bound. KeyNotFound for an unbound name; TransactionEffectError inside a
	transaction. primRemoveKey: and the public removeKey: announce the removal (#classRemoved for
	a class); this primitive method does not, and sent from elsewhere outside the load step it
	announces as primRemoveKey: does (the review's M1)."
	<primitive: #globalRemove>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primRemoveKey: aSymbol ].
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #copying }
SystemDictionary >> deepCopyInto: copies [
	"The global Smalltalk, a facility of the system whose identity is its meaning: my own deep copy
	(D180), as the protocol objects and the Kernel-Shared facilities are."
	^ self
]

{ #category : #copying }
SystemDictionary >> deepCopiesBySnapshot [
	"I am my own deep copy (deepCopyInto:), whoever may write me: deepCopy answers me as myself and
	never reads me (IdentityObject >> deepCopiesBySnapshot; D174 (3), D180)."
	^ false
]
