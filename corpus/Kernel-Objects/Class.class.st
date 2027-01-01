"I am the class of every instance-side class object. A class is a global, named behavior with a
metaclass as its class. Its name is bound in Smalltalk (the SystemDictionary) through the
synchronised binding-modification protocol (§1.10): rebinding a name does not alter existing
instances, descriptors or hashes. Its class-side state is constants (ADR-014, spec §4.9): the
class variables and class-side instance variables are bound by the class-side initialize and
sealed afterwards — in the boot phase for the classes of the corpus, by the definition for a
class defined at run time — unless the class header declares them var ('var Armed'), in which
case they stay shared cells that accept shareable values (ADR-011 E.3). Each read and each store
of a var variable is one shared access (spec §4.9.1, §3.3–3.4): linearizable outside a
transaction, part of the transaction's coherent view inside one — a class variable's binding
carries its own version word, a class-side instance variable's slot one of the session's stripes
(ADR-019 D.1, D.2). A compound update — a read and a store, or several variables kept consistent
with each other — is atomic only inside a transaction, which publishes its writes together or
none and retries when another writer intervened: 'Transaction atomic: [Hits := Hits + 1]'.
classSideDeclarations answers the forms the header gives the class-side variables (var, and the
local, dynamic and once of ADR-021 F.1), the record the in-image compiler and the browser read.

A class defined at run time (ADR-021 C.3, C.5; slice WS-A11.1) goes through Behavior primDefine:,
which answers it unbound and unsealed; its class-side initialize may bind the class variables;
privateSealDefined seals them (classSeal, the mechanism of bootstrapSeal); primBind (classBind,
the primitive method privateBind) links it into its superclass's subclasses and binds — or, for a
new version, rebinds — its name in Smalltalk in one publication under the world stop, the last
step. primUpdate: (classUpdate, the primitive method privateUpdate:)
applies the ordinary header changes in place — the comment, the category, the package, class
variables added with their forms and initial values or rules, a local, dynamic or once one served
by a facility in the image-shared region with the class's generated initializeDeclaredBindings
regenerated — and nothing else: a layout change, a value
class's fields or key, the superclass or the kind are a new version, whose old class stays
reachable, retired and unbound (§28.6.6). classVariableBindingAt: answers the binding object of a
class variable the class or a superclass declares, the literal a compiled method holds. An
existing class is never unsealed. PackageManager runs the sequence for the tools (slice WS-C8.2).
Since slice WS-MV1 (ADR-035 K.2, J.9) primDefine:, primBind and primUpdate: are System's methods
that announce their change to SystemChangeNotifier; the primitive methods privateDefine:,
privateBind and privateUpdate: announce nothing, and PackageManager's sequences call them under one
record of their own.

The five forms of a class-side binding (spec §4.9.1; ADR-021 F.1, F.3) and when to use each — a
class variable or class-side instance variable has exactly one, declared in the header, and every
marker but var is a shortcut for a constant binding holding a facility (the standard form, written
in the class-side initialize, beside each):
- a constant ('Limit'), bound by the class-side initialize and sealed: defaults and tables
  computed once at initialisation — the default; reading it costs nothing;
- once ('once Default := [ self new ]'; Default := WriteOnce rule: [ self new ]): a value computed
  lazily, the first time it is read, and never changed; the rule runs in the reading process
  (ADR-019 K.1), does no more than a transaction may (§4.9.5), and the first store wins;
- once without a rule ('once Settings'; Settings := WriteOnce new): a value the program stores once,
  because computing it has an external effect; a read before that signals UnboundBinding, and
  classVarIsBound: asks without one;
- var ('var Hits'): a shared cell with a named writer — a counter, a setting several processes
  read —, each access one shared access, a compound update atomic only inside a transaction;
- local ('local Cache := [ Dictionary new ]'; Cache := ProcessLocal fresh: [ Dictionary new ]): a
  per-process cache or setting, one value per process, no sharing;
- dynamic ('dynamic Current := nil'; Current := DynamicBinding default: nil): context passed down
  to the work a process starts (Current value: x during: [ ... ]), never stored into.
State with several writers, or with effects, belongs to a service — an actor owning it, reached
through a constant binding to its reference (ADR-014 §5) —, and a cache several processes fill is a
SharedCache (ADR-019 K.2), of which the constant holds the reference: 'Cache := (SharedCache new: 64)
reference', and a method writes SharedCache on: Cache, since the facade belongs to one process. A constant, once or var binding holds only data admissible for repeated
sharing; a class defined at run time gets its facilities from the declaration path (ADR-021 C.8),
so its hand-written class-side initialize stores only shareable data.

A retired version (ADR-021 C.5; spec §28.6.6): when PackageManager makes a new version of a class
— a header edit that changes its descriptor, layout, schema or kind —, primBind rebinds the name
to the new class, and the old one stays linked and reachable, unbound, with its descriptor, domain,
schema, methods and instances: old values keep their class, equality domain and hash (§1.10), and
no state migrates. Smalltalk at: answers the new class; PackageManager isRetired: and versionOf:
tell the versions apart, as the browser shows them. A removed class (Smalltalk removeKey:) is
retired the same way."
Class {
	#name : #Class,
	#superclass : #ClassDescription,
	#category : 'Kernel-Objects'
}

{ #category : #accessing }
Class >> instanceSide [
	^ self
]

{ #category : #accessing }
Class >> classVariableNames [
	"The names of the class variables declared in the class header, as an Array of Strings."
	<primitive: #classVariableNames>
	self primitiveFailed
]

{ #category : #accessing }
Class >> classVarNames [
	"Pharo's and VisualWorks' name for classVariableNames."
	^ self classVariableNames
]

{ #category : #accessing }
Class >> classSideDeclarations [
	"The forms the class header gives its class-side variables (ADR-014 §2; ADR-021 F.1): one
	fresh { name. form } Array per class variable or class-side instance variable the class
	declares with a form — the name a Symbol, the form #var, #local, #dynamic or #once —, in
	header order, the class variables first; a constant has no entry, so the Array is empty for a
	class whose class-side variables are all constants. The metaclass's declarations record read
	back (runtime layout version 8): what the in-image compiler desugars (ScopeAnalyser) and what
	the browser's header shows (slice WS-B6.3)."
	<primitive: #classSideDeclarations>
	self primitiveFailed
]

{ #category : #testing }
Class >> isMeta [
	^ false
]

{ #category : #initialization }
Class >> initialize [
	"Classes are initialised in the boot phase: Smalltalk bootstrapClasses runs every class-side
	initialize, the one place that binds class variables and class-side instance variables, and
	bootstrapSeal seals them afterwards (ADR-009, ADR-014). No lazy initialisation: a store after
	sealing fails unless the variable is declared var."
	^ self
]

{ #category : #private }
Class >> privateSealClassSide [
	"Seal my class side (ADR-014 §1; spec §4.9): my class variables and class-side instance
	variables not declared var become constants. Privileged: run by Smalltalk bootstrapSeal in
	the boot process; it fails anywhere else."
	<primitive: #bindingsSeal>
	^ self error: 'class-side state is sealed by the boot phase and code modification only'
]

{ #category : #accessing }
Class >> classVariableBindingAt: aSymbol [
	"The binding object of the class variable aSymbol that the receiver or a superclass declares
	(ADR-021 C.3, B.2: the object a compiled method's literal frame holds for the variable; spec
	§28.1) — a read-only { key. value } Array once sealed, a shared cell while unsealed or var.
	KeyNotFound when none is declared."
	<primitive: #globalBinding>
	^ KeyNotFound signalFor: aSymbol
]

{ #category : #'class definition' }
Class >> privateBind [
	"Publish the receiver, a class Behavior primDefine: answered, as the last step of its
	definition (ADR-021 C.3, C.5; spec §1.10, §28.3): under the world stop and in one publication,
	link it into its superclass's subclasses (and its metaclass into the superclass's metaclass's)
	and bind its name in Smalltalk as at:put: does — or rebind the name a class of a former
	version holds, which stays reachable and linked, retired (§28.6.6) —, the binding sealed and
	the code-modification epoch advanced. Only then do Smalltalk allClasses and Object
	withAllSubclasses list the class. The class side must be sealed first (privateSealDefined;
	ADR-014 §1: every published class side is sealed); a class already linked, or whose name is
	bound to something that is not a class, is refused. The primitive, without the announcement:
	primBind (System) calls me and announces #classDefined, or #classVersioned for a name a class
	held (slice WS-MV1; ADR-035 K.2); PackageManager's sequences call me alone and announce their
	own record (WS-C8.2). TransactionEffectError inside a transaction. Sent from elsewhere outside
	the build's load step, I announce as primBind does (the review's M1)."
	<primitive: #classBind>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primBind ].
	^ self error: 'cannot bind ', (Behavior nameOf: self), ': a class is bound once, after privateSealDefined, under a name that is free or names a class'
]

{ #category : #'class definition' }
Class >> privateSealDefined [
	"Seal the class side of the receiver, a class Behavior primDefine: answered and primBind has
	not published yet (ADR-021 C.3; ADR-014 §1): the class variables not declared var become
	constants, as bootstrapSeal makes the corpus's — the same mechanism. Refused for a published
	class: an existing class is never unsealed and never resealed (there is no classUnsealDuring:,
	C.3; a header change that needs re-initialisation is a new version, C.5).
	TransactionEffectError inside a transaction."
	<primitive: #classSeal>
	^ self error: 'only a class defined and not yet bound is sealed here'
]

{ #category : #'class definition' }
Class >> privateUpdate: aClassUpdate [
	"Apply the ordinary header changes of ADR-021 C.4 in place, under the world stop with the
	code-modification epoch advanced (C.3): an Array of key -> value pairs with #comment (a String
	or nil), #category and #package (a Symbol or nil), and #classVars — class variables to add,
	each a declaration as primDefine: takes it; { name. form. value } gives a constant or var
	binding its initial value (the optional re-initialisation C.3 names, since an existing class's
	initialize never re-runs), and a local, dynamic or once one takes its rule's source text: its
	facility is built into the image-shared region as primDefine: builds it and the class's
	generated initializeDeclaredBindings is regenerated with it (C.8, F.1). The new bindings are
	sealed unless var.
	Nothing else: a class-side instance variable (the class object's layout), an instance
	variable, a value class's fields or key, the superclass or the kind are a new version (C.5).
	InvalidDeclaration before effect for another key, a name already visible to the class or a rule
	that is not a literal or a block; BoundaryViolation for a value that may not be shared.
	TransactionEffectError inside a transaction. The primitive, without the announcement:
	primUpdate: (System) calls me and announces #classChanged (slice WS-MV1); PackageManager's
	ordinary header change calls me alone and announces its own record. Sent from elsewhere outside
	the build's load step, I announce as primUpdate: does (the review's M1)."
	<primitive: #classUpdate>
	(Behavior isCodeModifyingCaller: thisContext sender) ifFalse: [ ^ self primUpdate: aClassUpdate ].
	^ InvalidDeclaration signal: 'invalid class update for ', (Behavior nameOf: self), ': ', aClassUpdate printString
]
