"I am the one writer of compound code modification (ADR-014 §5's third system service; ADR-017 J;
ADR-021 C.1-C.6; slices WS-C8.1 and WS-C8.2): on my class side the façade and the sealed
reference of the service actor, on my instance side its behaviour — the package registry, the
classifier and the application of code changes. The boot phase spawns me (class-side initialize:
a named actor with a bounded mailbox that admits by waiting, Companion §3.2) and the image
carries me idle (ADR-017 H).

The one-writer rule. Every compound change the tools make — the browser's code.* operations
(WS-E8), class definitions, header changes, new versions and removals — reaches the image as one
request, PackageManager apply: aCodeChange, where CodeChange is the value hierarchy MethodSave,
MethodRemoval, PackageDefinition, PackageRemoval (slice WS-C8.1), ClassSave, ClassUpdate and
ClassRemoval (slice WS-C8.2). My turn is the structured-op lock of ADR-011: one writer,
non-reentrant turns in acceptance order (§13.1, §15.3), so two tools' compound changes never
interleave — the second request's compile begins only after the first request's install and
notification have completed. The primitives themselves stay individually atomic synchronization
boundaries (§28.3: each advances the code-modification epoch under its own publication), so a
direct Behavior >> addSelector:withMethod: or removeSelector: from application code — the tests'
fixtures use them — stays legal and safe outside me; I serialise compound changes, and every
change I apply is published to SystemChangeNotifier (ADR-021 C.7): #methodAdded, #methodChanged,
#methodRemoved from addSelector:withMethod: and removeSelector:; #packageDefined,
#packageChanged (since slice WS-K42) and #packageRemoved from my registry; #classDefined, #classChanged, #classVersioned and
#classRemoved for the classes.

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
a CodeChangeResult — kind, className, side, selector, category, epoch, warnings (empty: MethodCompiler
warningsFor:in: can fill them). A removal is removeSelector: and #methodRemoved. A method change's
class is the class bound to its name, as a class change's is (boundClassNamed:; slice WS-K7): a
name bound to no class — a removed class, a name every version of which was unbound, a class
declared at run time and never bound — is notFound, refused before effect.

The classifier (C.4; §28.6.1). classify: aClassDefinition against: aClass — a request, answered in
my turn and changing nothing (the dry run of the browser's code.classify) — compares a header,
Kernel-Compiler's ClassDefinition as ClassDefinitionReader reads it, with the class's reflective
state, row by row as C.4's table reads, the comparison B.4's headers leg makes: the comment, the
category, the package when the new one's #temporaries and #classVariables policies equal the old
one's, class variables added with their forms are ordinary; other instance variables
of an ordinary identity class, and nothing else beside what is ordinary, change the layout
(#layoutChanging; §28.3, D274); the superclass, the kind, the type
(Behavior >> instanceShape, slice WS-E8.4), any other change of the instance variables, a value class's fields, equality key and
constraints, an exception's escape schema, the export projection, a class variable removed or its
form or rule changed (local N and local N := nil being one declaration), the class-side instance
variables (any change: the class object's layout) and the package with other policies are
descriptor-changing; a rename, #domain, Object as the superclass, an unknown package or a type no
run-time class may have, and anything beyond the comment and the category of a class of the
kernel's packages (Kernel-*, System, SUnit) are refused. The answer is a Classification { kind,
properties, newVersionPossible, subclasses, text }; classifiedProperties lists the properties.

Class definition (C.3). A ClassSave — the package, the Tonel header text, the comment, newVersion
and the methods — defines a class of any kind into a package my registry holds (a boot package or
one defined at run time, never a kernel package): the header is read (a ParseError is
compileFailed), every method is compiled first against the new definition — ScopeAnalyser
forDefinition:superclass:meta:, by B.5's parallelCollect: when there are
parallelCompileThreshold or more, as the fixpoint compiles —, and any failure refuses the whole
definition before effect, every failure listed (compileFailed); a protected selector of a value
class is refused before effect too. Then Behavior privateDefine: (the classDefine argument built
from the ClassDefinition: #instVars or #fields, the class-side declarations as { name. form.
rule } with the rule's source text, never evaluated, #escapeSchema and #exportProjection as
pairs, #package; an InvalidDeclaration is refused, nothing defined), the methods installed by the
install primitive (privateAddSelector:withMethod:, which announces nothing: the class's own record
covers them), the class-side initialize when the class side defines one (never
initializeDeclaredBindings, which classDefine generated and whose facilities it built: C.8),
privateSealDefined, privateBind — the subclasses links and the name in one publication — and
#classDefined, one record whose advances are the definition's, the installations' and the
binding's (slice WS-MV1: the primitives' own selectors announce, so my sequences call the private
primitive methods and announce once); the reply carries D.1's
{ name, kind, version, epoch }. A name bound to a class is refused (a ClassUpdate changes a header,
a new version replaces the class). An abandoned definition — its class-side initialize failed —
answers refused with the exception's text, and when ADR-011 E.3 refused a class-side store
(BoundaryViolation) the text adds C.8's sentence: a class defined at run time may hold only
shareable data in its class-side bindings; nothing else changed (the unbound class stays in the
class table, never listed; since slice WS-MV1 announced as #classDeclared, the epochs its
definition and installations advanced so covered).

Header changes in place (C.4's ordinary edits). A ClassUpdate is classified first: #noChange
answers without a change record, #ordinary goes through Class >> privateUpdate: — the comment, the
category, the package, the added class variables — and #classChanged, and #descriptorChanging or
#refused is answered as refused with the classification (its properties and newVersionPossible),
nothing changed.

Instance variables (#layoutChanging; §28.3, Layout modification of identity classes; D274). The
class and every object of it, and of the classes below it, that exists get them in one event
(reshape:by:to:from:, over Behavior class >> privateReshape:), with the rest of the header change
and with the methods that the ClassUpdate brings: all of it is compiled and checked first, and a
refusal leaves everything as it was. The new variable holds nil in each object; identity, hash and
the other contents stay, and no method of an object runs. The class keeps its version. Variables go,
change their places and get other names in the same way, and a class below with variables of its own
follows with its objects. Two things the change has to bring: whether a variable that goes while
another comes is the same one (ClassUpdate renamed), for otherwise its contents would be lost without
a word: until somebody has said it the header is #refused, and its VariableChanges are open. And the
methods that use a variable which goes, those of the classes below too, or the refusal names them. Where
a variable only gets another name, I write the name into the sources of the methods that use it, which
are compiled in the same event (VariableRenamer, renamedMethods:by:in:to:). What stands in the way
otherwise, such as an escape schema, makes the header #descriptorChanging, and the Classification's
reason says what to do (layoutChangeOf:to:renamed:). A dry run counts the objects that have something in
a variable that goes, so that a person is asked before it is gone (counted:of:to:renamed:from:).

What a name means. After a change the image means what its sources mean. A method that used a class
variable or a global by the name of a new instance variable or a new class variable, in the class or
in one below it, is compiled anew in the same event and means the new variable, as if it were saved
again; the result's warnings name it (methodsThatMean:in:but:). A new class variable whose name the
rule of another one uses is #descriptorChanging, for what a rule has made stays as it was
(ruleThatMeans:in:). A new version compiles every method anew; its warnings name those that mean
something else by a name, as after a variable was left out whose name a global has
(meaningsChangedFrom:to:superclass:models:triples:).

The objects of a subclass of RemoteObject keep the variables they have, and no new version of such a
class is offered: layoutAdviceOf: says why, and what to do instead, in the words of the nearest class
up the line whose class side declares them in a pragma.

New versions (C.5; §28.6.2-28.6.6; F-34.3-186's layout-change leg). A ClassSave with newVersion
true replaces the class bound to the header's name, also where the change could be made in place:
refused when the classification refuses the header, for a class with subclasses (D37 question 12, the refusal naming them) or of the kernel,
and in an image without sources; otherwise every method of the old class and metaclass is
recompiled from its sourceCode against the new definition (the generated initializeDeclaredBindings
skipped, the save's methods replacing the old ones of their selectors), every failure listed
before any effect; then classDefine under the bound name — a fresh descriptor and nominal domain
for a value, a fresh class index, a fresh schema —, the methods, the class-side initialize,
privateSealDefined, privateBind rebinding the name, #classVersioned with the epoch after the rebind.
The old class is retired: unbound, still linked, its descriptor, domain, schema, methods and
instances kept, so old values keep their class, domain and hash and no state migrates (§28.6.2
step 5; Example07ValueVersions shows the application's migration). versionOf: answers a class's
number among the versions of its name; isRetired: applies C.5's rule as written — the class's name
is not bound to it, which a removed class and a class defined at run time and never bound meet
too —, the rule ToolSession >> isRetiredClass: applies for the browser. Since slice WS-K43 I
read a class's name through Behavior nameOf:, the name it was defined under, wherever I take it
— isRetired:, the removal's removeKey:, the results' className, the selector index, the classes of
a package —, never through name, which the class's own class side may override (D6); since the
slice's review its kind, sides, package, category and comment likewise (Behavior isClass:,
isMeta:, classOf:, instanceSideOf:, packageOf:, categoryOf:, commentOf:). Since slice WS-K44 every
other read of a class too — the classifier's superclass, instance and class variables, class-side
declarations, shape, value kind and descriptor, the sources, the selector index, the journal's
prior states (Behavior superclassOf:, methodDictionaryOf:, methodOf:at: and kin) — and every
change I make to one: a save's and a removal's install (Behavior in:addSelector:withMethod:,
in:removeSelector:), the header change in place (privateIn:update:) and a definition's and a new
version's steps (privateIn:addSelector:withMethod:, privateSealDefined:, privateBind:), so that a
class side overriding any of them, legal, neither misleads my classification nor keeps a change
from being made; the class-side initialize alone is sent to the class, as its own.

Removal and packages (C.6). A ClassRemoval refuses a class of the kernel's packages and a class
with subclasses (the refusal names them), otherwise unbinds the name through Smalltalk removeKey:
— which publishes #classRemoved — and leaves the class object to reachability (§28.6.6: its
instances and the code that names it keep it). The package registry: Package records by name —
the packages the image was built from, Smalltalk packages (WS-B7.1's values), copied into my own
dictionary in my init turn at boot, and the packages defined at run time as Package records of
their own (#immutable policies, ADR-012, ADR-014). A class is created into an existing package
only, its PACKAGE slot naming it, so classNamesInPackage: and the package removal's check see it;
a package removal refuses a package with classes bound to their names or one another package
requires. Since slice WS-K42 (ADR-035 K.4 item 3) a PackageDefinition that redefines
(redefining:requires:comment:) replaces the record of a package the registry holds — its
requirements and its comment, its policies kept — and publishes #packageChanged, or answers
#noChange when the record would stay as it is; notFound for a package the registry does not hold,
refused for a requirement it does not hold or one that would make the package require itself (a
cycle, requirementCycleOf:through:); a workspace's evaluation is refused any redefinition before
its request (CodeChangeConflict, redefinitionConflictOfEvaluation:), and a package's prior state
carries its comment (priorStateOfPackage:). packageNames, packageNamed:, includesPackage:,
classNamesInPackage:, versionOf:, appliedCount and, since slice WS-K46, classesOfPackage:,
packageCensus, retiredIndexBuilds and retiredRowsRead are requests. I load no parcel (the staged-conformance statement, ADR-021 A.2:
parcels are M10's).

The selector index (ADR-022 J row 7; slice WS-E9.1). implementorsOf: aSymbol answers the classes
bound to their names whose own method dictionary holds aSymbol, as { className. side } pairs (side
#instance for the class, #class for its metaclass), and sendersOf: aSymbol the methods whose literal
frame, or a block's, holds it, as { className. side. selector } triples — both requests, read-only
Arrays of read-only Arrays of Symbols, sorted by name, side and selector. The index is two
IdentityDictionaries, one a side, from a selector to the Array of the names of the classes defining
it (most of one name; an Array is walked faster than a set): keys and elements are Symbols, values,
so nothing in it is weak or needs to be (ADR-023 E.1's verdict). It is built at the first query of
a session, not at boot: the code-modification epoch that tells whether it is exact (§28.3) starts
again in every session, so an index the boot left in the image could not be checked against it; the
image stays as it was; and a session no tool asks pays nothing. The first query walks the classes
bound to their names (the global table, as classesInPackage: reads it; since slice WS-K76 Smalltalk
boundClasses, one pass, where a lookup a global made the walk quadratic in the globals), a walk the
epoch brackets and repeats when a modification came between (walkAttempts). I maintain it in place
at every change I apply, which is how the one writer keeps it exact: a method saved or removed
enters or withdraws one name, a class definition or a new version enters the new class's selectors
under its name (the old version's withdrawn first), a header change enters the class's own again (a
regenerated initializeDeclaredBindings), a class removal withdraws them. Every code-modification
primitive advances the epoch once, so a change of mine advances it by a number I know — 1 for a
method saved or removed, a header change or a class removal, 2 plus the methods for a definition or
a new version —; the index stays exact, at the epoch after the change, when it was exact before and
the epoch moved by exactly that number. Any other advance — a test fixture's direct
addSelector:withMethod:, Smalltalk at:put:, a class-side initialize that changes code — leaves the
index to be built again by the next query (index:afterAdvancing:from:, validIndex). So every answer
is exact at the turn that gives it: an index whose epoch is the current one has seen every
modification. selectorIndexBuilds answers how many walks built it in the session.

The retired index (slice WS-K46; ADR-021 C.5's amendment; WS-SL1's finding: a listing walked every
linked class and read every retired version, so that a session that redefines classes made its
own package's listing slower with every version). C.5's retired classes stay linked, reachable,
unbound and listed; I keep them apart besides, by package — a version a new one replaced, a
removed class, a class declared at run time and never bound —, each as a row read once: {
class. name. superclass. kind. category. version. identityHash } (class side's
retiredRowOf:version:), read when I retire the class, or for one a walk found at its package's
first listing after the walk (rowsOfPackage:). classesOfPackage: answers a package's { held. live. retired }: its live
classes from the global table, as classesInPackage: reads it, with their versions, and its retired
versions' rows, copied; packageCensus counts every package's live classes and retired versions; so
the browser's classes pane, code.packages and MCP's list_classes visit no retired version, and ask
no version class by class. The index follows the selector index's rule: built by one walk of the
linked classes at the first query of a session, bracketed by the epoch; maintained in place at
every change I apply (index:retiring:afterAdvancing:from:: a removal's class and the version a new
one replaced entered, every other change's advances accounted for); built again by the next query
after any advance I did not make (validRetiredIndex) — the only walk that visits a retired version.
retiredIndexBuilds answers how many walks built it in the session.

Every refusal leaves the image as it was (D.2); apply: answers the result or signals
CodeChangeRefused with the refusal value, apply:ifRefused: answers the result or the value of its
block with the CodeChangeRefusal (compileFailed, stale, refused, unavailable, notFound) — the web
tools map it onto their error tags. Inside a transaction a request to me is a service request,
refused before effect with TransactionEffectError (ADR-019 H.4): the send itself is refused, so
nothing is compiled either. A request from one of my own turns cannot complete (§15.9.1) and is
refused with an Error before it is sent.

My turns pass two checkpoints a test may constrain (ADR-011 A.1): #packageManagerApplying at the
start of every apply: turn and #packageManagerCompiled between a save's compile and its install —
a method's, or a class definition's or new version's methods' —, under my actor's name as the
role ('PackageManager').

The change journal's seam (ADR-035 J.3, J.9; slice WS-MC1a). After each apply that changed
something, in the same turn, I record the change through ChangeJournal record: — the one seam —
as a ChangeJournalEntry of kind #codeChange: the request, its target's prior state (priorStateOf:,
read before the apply), a sequence number of mine (one per change; the result carries it,
CodeChangeResult >> sequence), the epoch after it and the workspace handle the request came with,
so the journal's order is my apply order, never the sessions' send order. The files the sources writer
writes for the change cannot be in that entry: the writer is asked by the session after my turn,
and the writer's turns ask me (packageNames, packageNamed:), so a turn of mine waiting on the
writer would deadlock; the entry says instead whether a files entry follows (files #follow: the
session holds a writer, and records the files it wrote, an empty list included, keyed by this
entry's sequence number) or none (files #(): nothing is written for the change). That is the
integrator's ruling within D122. apply:origin:filesFollow:ifRefused: is a tool's request,
carrying the handle and the flag; apply: and apply:ifRefused: carry the calling process's origin
and say that nothing is written. My turn applies the change with ChangeJournal origin bound to
the handle, so the change records my installs announce carry it too (SystemChange >> origin), and
with ChangeJournal isThroughTools true for a tool's request alone (SystemChange >>
isThroughTools): an evaluation's own apply: is the image's alone, as F.3 has it. With no
recorder installed — until WS-RJ1 — the seam records nothing and the prior state is not read."
Class {
	#name : #PackageManager,
	#superclass : #IdentityObject,
	#instVars : [ 'packages', 'applied', 'versions', 'instanceImplementors', 'classImplementors', 'indexEpoch', 'indexBuilds', 'journalSequence', 'retired', 'retiredEpoch', 'retiredBuilds', 'retiredReads', 'names', 'starred' ],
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
PackageManager class >> serviceProtocol [
	"The selectors my service takes a turn of (acceptsActorMessage:; ADR-017's amendment on an actor's protocol, slice WS-MV6): those my class side sends it. Every other — a private method of mine, instVarAt:put:, perform:with: — is refused before it runs, whoever holds the reference (classVarNamed: 'Service')."
	^ #(#applied #apply:origin:filesFollow:throughTools: #apply:origin:writer:filesFollow:throughTools:expecting: #classesOfPackage: #classesExtendedBy: #classify:package:renamed:against: #classNamesInPackage: #classStateOf: #expectationOf: #implementorsOf: #includesPackage: #objectsOfPackages: #packageCensus #packageNamed: #packageNames #packageOfCategory: #packagesOfCategories: #methodsNamingPackage: #retiredIndexBuilds #retiredRowsRead #selectorIndexBuilds #sendersOf: #stateTextOf: #versionOf:)
]

{ #category : #constants }
PackageManager class >> changeClasses [
	"The code changes I apply, my own classes (slice WS-MV6): a change of any other class — a subclass a program defined — is refused before it reaches my turn and in it (isPlainChange:), since my turn sends a change its protocol (applyIn:, kind, source, …), whose methods would run there."
	^ { MethodSave. MethodRemoval. PackageDefinition. PackageRemoval. ClassSave. ClassUpdate. ClassRemoval }
]

{ #category : #testing }
PackageManager class >> isPlainChange: anObject [
	"Whether anObject is a change of one of my own classes (changeClasses) whose every field is plain data — nil, a Boolean, an Integer, a Symbol, a String, an Array of such —, each told by its class without a message to it (SystemChange class >> classOf:, isPlainData:; slice WS-MV6): so that no object a program made runs a method of its class in my turn, which applies the change with a tool's writer bound, where it could walk thisContext to me and change the image's code past every check (the audit's group 10)."
	| class |
	class := SystemChange classOf: anObject.
	(self changeClasses includes: class) ifFalse: [ ^ false ].
	1 to: class instanceVariableNames size do: [ :index |
		(SystemChange isPlainData: (anObject instVarAt: index)) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #testing }
PackageManager class >> isPlainDefinition: anObject [
	"Whether anObject is a ClassDefinition — what ClassDefinitionReader reads from a header — whose fields are plain data all the way down (isPlainDeep:depth:), told by class without a message to it (slice WS-MV6): what classify:package:against: takes into my turn."
	^ (SystemChange classOf: anObject) == ClassDefinition and: [ self isPlainDeep: anObject depth: 6 ]
]

{ #category : #testing }
PackageManager class >> isPlainDeep: anObject depth: anInteger [
	"Whether anObject is plain data at most anInteger levels deep, each told by its class (slice WS-MV6): nil, a Boolean, a number, a Character, a Symbol, a String, a ByteArray; an Array, a LiteralArray, an Association, a ClassDefinition, a VariableDeclaration, an EscapeSchemaDefinition or an ExportProjectionDefinition — what a header's definition holds — of such."
	| class |
	(anObject == nil or: [ anObject == true or: [ anObject == false ] ]) ifTrue: [ ^ true ].
	class := SystemChange classOf: anObject.
	({ SmallInteger. LargeInteger. Character. Symbol. String. ByteArray } includes: class) ifTrue: [ ^ true ].
	((Behavior nameOf: class) == #Float and: [ (Smalltalk at: #Float ifAbsent: [ nil ]) == class ]) ifTrue: [ ^ true ].
	anInteger > 0 ifFalse: [ ^ false ].
	(class == Array or: [ class == LiteralArray ]) ifTrue: [ ^ anObject allSatisfy: [ :each | self isPlainDeep: each depth: anInteger - 1 ] ].
	class == Association ifTrue: [ ^ (self isPlainDeep: anObject key depth: anInteger - 1) and: [ self isPlainDeep: anObject value depth: anInteger - 1 ] ].
	({ ClassDefinition. VariableDeclaration. EscapeSchemaDefinition. ExportProjectionDefinition } includes: class) ifFalse: [ ^ false ].
	1 to: class instanceVariableNames size do: [ :index |
		(self isPlainDeep: (anObject instVarAt: index) depth: anInteger - 1) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #testing }
PackageManager class >> isPlainExpectation: anObject [
	"Whether anObject is what expecting: takes as plain data (slice WS-MV6): nil, a String, or an Array of entries of Strings, told by class."
	anObject == nil ifTrue: [ ^ true ].
	(SystemChange isPlainName: anObject) ifTrue: [ ^ true ].
	(SystemChange isPlainData: anObject) ifFalse: [ ^ false ].
	^ self isExpectationList: anObject
]

{ #category : #constants }
PackageManager class >> mailboxCapacity [
	"How many accepted requests may wait for their turn before a requesting process waits for room."
	^ 1024
]

{ #category : #constants }
PackageManager class >> parallelCompileThreshold [
	"From how many methods a class definition or a new version compiles them by one plain
	parallelCollect: (ADR-021 B.5), as the fixpoint compiles a package; fewer compile in the turn."
	^ 8
]

{ #category : #constants }
PackageManager class >> classifiedProperties [
	"The header properties the classifier compares (ADR-021 C.4), in the order a
	Classification lists them."
	^ #(#name #superclass #kind #type #instanceVariables #fields #equalityKey #constraints #domain #escapeSchema #exportProjection #classVariables #classInstanceVariables #package #category #comment)
]

{ #category : #constants }
PackageManager class >> classSideStateText [
	"ADR-021 C.8's sentence for a class-side store ADR-011 E.3 refused in a class defined at run
	time (the owner's decision D37, question 16: a′)."
	^ 'a class defined at run time may hold only shareable data in its class-side bindings; allocate shared state in SharedStorage or behind a service'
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
	was changed (ADR-021 C.1-C.6). Refused before effect inside a transaction
	(TransactionEffectError, ADR-019 H.4); InvalidArgument for anything but a CodeChange."
	^ self apply: aCodeChange ifRefused: [ :refusal | CodeChangeRefused signalFor: refusal ]
]

{ #category : #applying }
PackageManager class >> apply: aCodeChange ifRefused: aBlock [
	"As apply:, answering the value of aBlock with the CodeChangeRefusal (its tag one of
	compileFailed, stale, refused, unavailable, notFound) instead of signalling it. Not a tool's
	request (apply:origin:filesFollow:ifRefused:): the change is made for the calling process's
	ChangeJournal origin, and no file is written for it (slice WS-MC1a; F.3). Since the review of
	slice WS-MV3 (M1; ADR-035 K.4 item 6) a workspace's evaluation that saves or removes a method
	another writer changed last is refused with CodeChangeConflict, before any effect, as the
	announcing install path refuses it: my turn does that, which knows who sent the request
	(applyForEvaluation:)."
	(self isPlainChange: aCodeChange) ifFalse: [ ^ InvalidArgument signal: 'PackageManager apply: takes a CodeChange value of its own classes, of plain data: a MethodSave, MethodRemoval, PackageDefinition, PackageRemoval, ClassSave, ClassUpdate or ClassRemoval (no subclass a program defined)' ].
	^ self reply: (self request: #apply:origin:filesFollow:throughTools: withArguments: { aCodeChange. ChangeJournal origin. false. false }) ifRefused: aBlock
]

{ #category : #private }
PackageManager class >> withoutLosses: aCodeChange [
	"aCodeChange as a workspace's evaluation or test run may make it: a ClassUpdate takes no value from any object, whatever
	it says: only the user says that values may go, and define_class asks them (§28.3, D274; ADR-035 K.4 item 6)."
	aCodeChange kind == #classUpdate ifFalse: [ ^ aCodeChange ].
	^ ClassUpdate
		className: aCodeChange className
		definition: aCodeChange definition
		comment: aCodeChange comment
		methods: aCodeChange methods
		renamed: aCodeChange renamed
		removed: #()
]

{ #category : #private }
PackageManager class >> lossesOfEvaluation: aReply [
	"Why a workspace's evaluation or test run is refused the change of a class's variables, where aReply is the refusal of one that takes values from objects (withoutLosses:), a sentence; else nil."
	| classification losses |
	aReply isRefusal ifFalse: [ ^ nil ].
	classification := aReply classification.
	(classification isNil or: [ classification changes isNil or: [ classification changes isOpen ] ]) ifTrue: [ ^ nil ].
	losses := classification changes lossesBeyond: #().
	losses isEmpty ifTrue: [ ^ nil ].
	^ 'an evaluation or a test run in an MCP workspace takes no values from objects that exist: ', (VariableChanges textOfLosses: losses), '. Change the header of ', classification changes className asString, ' with define_class, which asks the user whether they may go'
]

{ #category : #private }
PackageManager class >> conflictOfEvaluation: aCodeChange [
	"Why a workspace's evaluation may not make aCodeChange — a method's save or removal whose method another writer changed last (SystemChangeNotifier conflictOfEvaluationIn:selector:), since slice WS-MV3b (WS-MV3's follow-up 1) a class's definition, new version, header change or removal over a class another writer changed last, or one of whose methods another writer changed last — the methods a definition brings are installed by my private sequence, past the install point's check —, and a package's removal over such a class of it (conflictOfEvaluationForName:methods:) —, since the review of slice WS-K42 (M1) any redefinition of a package's record (redefinitionConflictOfEvaluation:) —, or nil."
	| kind class behavior selector |
	kind := aCodeChange kind.
	(#(#classSave #classUpdate #classRemoval #packageRemoval) includes: kind) ifTrue: [ ^ self classConflictOfEvaluation: aCodeChange ].
	(kind == #packageDefinition and: [ aCodeChange redefines ]) ifTrue: [ ^ self redefinitionConflictOfEvaluation: aCodeChange ].
	(kind == #methodSave or: [ kind == #methodRemoval ]) ifFalse: [ ^ nil ].
	class := Smalltalk at: aCodeChange className asSymbol ifAbsent: [ nil ].
	(class ~~ nil and: [ (Behavior isClass: class) ]) ifFalse: [ ^ nil ].
	behavior := aCodeChange side == #class ifTrue: [ (Behavior classOf: class) ] ifFalse: [ class ].
	selector := kind == #methodRemoval
		ifTrue: [ aCodeChange selector ]
		ifFalse: [ [ (Parser parseMethod: aCodeChange source) selector ] on: Error do: [ :error | error return: nil ] ].
	selector isNil ifTrue: [ ^ nil ].
	^ SystemChangeNotifier conflictOfEvaluationIn: behavior selector: selector asSymbol
]

{ #category : #private }
PackageManager class >> redefinitionConflictOfEvaluation: aPackageDefinition [
	"conflictOfEvaluation: for a package's redefinition (the review of slice WS-K42, M1): a workspace's evaluation or test run never redefines a package's record — before the slice it could change no record of a package that exists, and the notifier keeps no writer of a record to ask by —, so that its own apply: cannot replace another writer's record, the image's own (D143) or, under a project, the kernel's unasked; define_package on the base list_packages answered does, and asks the user. Answers the refusal's text, or nil outside such an evaluation."
	ChangeJournal isWorkspaceEvaluation ifFalse: [ ^ nil ].
	^ 'an evaluation or a test run in an MCP workspace does not redefine the package ', aPackageDefinition name printString, ': redefine its comment or requirements with define_package on the base list_packages answered, which asks the user where another writer changed it last'
]

{ #category : #private }
PackageManager class >> toolsFormInEvaluationText [
	"The tools' forms of apply: (apply:origin:filesFollow:ifRefused:, apply:origin:writer:filesFollow:expecting:ifRefused:) name a writer and the files that follow, the tools' words: a workspace's evaluation or test run is refused them with CodeChangeConflict (slice WS-MV3b, its review's m1: through them an evaluation named another writer and replaced its method unasked). Its own changes go through apply:, which checks them as its installs are."
	^ 'an evaluation or a test run in an MCP workspace applies its changes with PackageManager apply:, never through the tools'' forms (apply:origin:filesFollow:ifRefused:, apply:origin:writer:filesFollow:expecting:ifRefused:), which name a writer: change another writer''s code with the tools — save_method, define_class — on its base, which ask the user'
]

{ #category : #private }
PackageManager class >> classConflictOfEvaluation: aCodeChange [
	"conflictOfEvaluation: for a class change or a package's removal (slice WS-MV3b): its class's name — a ClassSave's from its header —, the methods counting for a definition, a new version and a removal of a bound class and for a ClassUpdate that brings methods, the header alone for any other ClassUpdate; for a PackageRemoval each class bound in the package."
	| kind name bound |
	ChangeJournal isWorkspaceEvaluation ifFalse: [ ^ nil ].
	kind := aCodeChange kind.
	kind == #packageRemoval ifTrue: [
		(Smalltalk allClasses select: [ :each | (Behavior packageOf: each) = aCodeChange name asSymbol ]) do: [ :each |
			(SystemChangeNotifier conflictOfEvaluationForName: (Behavior nameOf: each) methods: true) ifNotNil: [ :text | ^ text ] ].
		^ nil ].
	name := kind == #classSave
		ifTrue: [ [ (ClassDefinitionReader read: aCodeChange definition) name ] on: Error do: [ :error | error return: nil ] ]
		ifFalse: [ aCodeChange className ].
	name isNil ifTrue: [ ^ nil ].
	bound := Smalltalk at: name asSymbol ifAbsent: [ nil ].
	kind == #classUpdate ifTrue: [
		aCodeChange methods do: [ :each |
			(each size > 3 and: [ (each at: 4) ~~ name asSymbol and: [ Smalltalk includesKey: (each at: 4) ] ]) ifTrue: [
				(SystemChangeNotifier conflictOfEvaluationForName: (each at: 4) methods: true) ifNotNil: [ :text | ^ text ] ] ] ].
	^ SystemChangeNotifier
		conflictOfEvaluationForName: name asSymbol
		methods: ((kind ~~ #classUpdate or: [ aCodeChange methods notEmpty ]) and: [ bound ~~ nil and: [ (Behavior isClass: bound) ] ])
]

{ #category : #private }
PackageManager class >> reply: aReply ifRefused: aBlock [
	"A reply of apply:origin:filesFollow:throughTools:: the result, or aBlock's value with the refusal; in a workspace's evaluation CodeChangeConflict for what my turn doesn't let one do (applyForEvaluation:)."
	(aReply isRefusal and: [ aReply reason == #CodeChangeConflict and: [ ChangeJournal isWorkspaceEvaluation ] ]) ifTrue: [ ^ CodeChangeConflict signal: aReply text ].
	aReply isRefusal ifTrue: [ ^ aBlock value: aReply ].
	^ aReply
]

{ #category : #applying }
PackageManager class >> apply: aCodeChange origin: anOriginOrNil filesFollow: aBoolean ifRefused: aBlock [
	"As apply:ifRefused:, for a tool's request (ADR-035 J.3, J.9; slice WS-MC1a): anOriginOrNil the
	handle of the MCP workspace the change is made for (a String) or nil, aBoolean whether the
	requester records the files its sources writer writes for the change through ChangeJournal
	record: once the writer answered — the change's journal entry says so (files #follow), so that a
	missing files entry always means a crash between the two. InvalidArgument for anything but a
	CodeChange, an origin that is not a String or nil, or a flag that is not a Boolean."
	| reply |
	(self isPlainChange: aCodeChange) ifFalse: [ ^ InvalidArgument signal: 'PackageManager apply: takes a CodeChange value of its own classes, of plain data: a MethodSave, MethodRemoval, PackageDefinition, PackageRemoval, ClassSave, ClassUpdate or ClassRemoval (no subclass a program defined)' ].
	(anOriginOrNil isNil or: [ anOriginOrNil isKindOf: String ]) ifFalse: [ ^ InvalidArgument signal: 'the origin of a change is a workspace handle, a String, or nil' ].
	(aBoolean == true or: [ aBoolean == false ]) ifFalse: [ ^ InvalidArgument signal: 'filesFollow: takes true or false' ].
	reply := self request: #apply:origin:filesFollow:throughTools: withArguments: { aCodeChange. anOriginOrNil. aBoolean. true }.
	^ self reply: reply ifRefused: aBlock
]

{ #category : #applying }
PackageManager class >> apply: aCodeChange origin: anOriginOrNil writer: aWriterOrNil filesFollow: aBoolean expecting: aPriorStateTextOrNil ifRefused: aBlock [
	"As apply:origin:filesFollow:ifRefused:, a tool's request, naming its writer and, for a replay, the prior state it expects (slice WS-RJ1; ADR-035 J.3, J.4 item 4). aWriterOrNil names who asks, as the change journal's entry keeps it — 'workspace w…' for an MCP workspace's call, 'browser session 3' for a browser tab's, 'mcp' for an MCP call naming no workspace (ToolSession >> writer) —, so that recovery tells whose change is whose. aPriorStateTextOrNil, the state an offered entry found as ChangeJournal textOfState: wrote it: in the manager's turn, before anything is applied, a target in another state refuses the change as stale, naming both; since slice WS-MV2 also a class pane's base and since WS-MV3's review every MCP write's, in one form, an expectation list (isExpectationList:) whose entry for the change's target — { key. state }, for a class { key. state. comment } (classStateOf: or expectationOf: and the comment loaded) — the turn compares with the target's state and the class's comment; nil expects nothing."
	(self isPlainChange: aCodeChange) ifFalse: [ ^ InvalidArgument signal: 'PackageManager apply: takes a CodeChange value of its own classes, of plain data: a MethodSave, MethodRemoval, PackageDefinition, PackageRemoval, ClassSave, ClassUpdate or ClassRemoval (no subclass a program defined)' ].
	(anOriginOrNil isNil or: [ anOriginOrNil isKindOf: String ]) ifFalse: [ ^ InvalidArgument signal: 'the origin of a change is a workspace handle, a String, or nil' ].
	(aWriterOrNil isNil or: [ aWriterOrNil isKindOf: String ]) ifFalse: [ ^ InvalidArgument signal: 'the writer of a change is a String or nil' ].
	(aBoolean == true or: [ aBoolean == false ]) ifFalse: [ ^ InvalidArgument signal: 'filesFollow: takes true or false' ].
	(aPriorStateTextOrNil isNil or: [ (aPriorStateTextOrNil isKindOf: String) or: [ self isExpectationList: aPriorStateTextOrNil ] ])
		ifFalse: [ ^ InvalidArgument signal: 'expecting: takes a prior state''s text, a list of { target key. state''s text } or { target key. state''s text. comment } entries, or nil' ].
	^ self reply: (self request: #apply:origin:writer:filesFollow:throughTools:expecting: withArguments: { aCodeChange. anOriginOrNil. aWriterOrNil. aBoolean. true. aPriorStateTextOrNil }) ifRefused: aBlock
]

{ #category : #testing }
PackageManager class >> isExpectationList: anObject [
	"Whether anObject is a list of expectations by target — the one form PackageManager's turn compares for a write's base, the MCP endpoint's and the browser's class pane's alike (the review of slice WS-MV3, carried over from WS-MV2's review, m5; ADR-035 K.3, K.4 item 3): an Array of entries { target key. state's text } or, for a class, { target key. state's text. comment }, all Strings, the key as keyOfChange: writes it. A class pane's base { state. comment } of slice WS-MV2 is the entry { 'class <name>'. state. comment } (ToolSession >> classBaseOf:class:)."
	^ anObject isArray and: [ anObject allSatisfy: [ :each |
		each isArray and: [ (each size = 2 or: [ each size = 3 ]) and: [ each allSatisfy: [ :part | part isKindOf: String ] ] ] ] ]
]

{ #category : #'accessing classes' }
PackageManager class >> stateTextOf: aTargetKey [
	"A request: the state of the target aTargetKey names — 'method <class> <side> <selector>', 'class <name>', 'package <name>' (keyOfChange:) — as the change journal writes a prior state (ChangeJournal textOfState:), 'absent' for none: what an MCP write expects of its target in the turn that applies it, read before its base is checked (the review of slice WS-MV3: the base compared in the manager's turn, as WS-MV2 compares a class pane's)."
	^ self request: #stateTextOf: with: aTargetKey
]

{ #category : #'accessing classes' }
PackageManager class >> expectationOf: aTargetKey [
	"A request: the entry of an expectation list (isExpectationList:) for the target aTargetKey names, read in one turn — { key. state } (stateTextOf:), and for a class bound to its name { key. state. comment }, its comment '' for none —, read-only."
	^ self request: #expectationOf: with: aTargetKey
]

{ #category : #testing }
PackageManager class >> isApplying [
	"Whether the caller is a turn of the service — the one writer applying a change (slice WS-MC1a); a change record says whether it was a tool's request (SystemChange >> isThroughTools). False before the boot phase spawned it."
	^ Service notNil and: [ Actor current == Service ]
]

{ #category : #classifying }
PackageManager class >> classify: aClassDefinition against: aClass [
	"The Classification of the header aClassDefinition — ClassDefinitionReader's value — as an edit
	of aClass (ADR-021 C.4; §28.6.1), its package the header's #package or else the class's own: a
	request answered in the manager's turn, a dry run that changes nothing."
	^ self classify: aClassDefinition package: nil against: aClass
]

{ #category : #classifying }
PackageManager class >> classify: aClassDefinition package: aPackageNameOrNil against: aClass [
	"As classify:against:, with the package the edit moves the class to (D.1's code.classify {
	definition, package }; nil: the header's #package, else the class's own). InvalidArgument
	for a definition that is not a class header or a receiver that is not a class."
	^ self classify: aClassDefinition package: aPackageNameOrNil renamed: nil against: aClass
]

{ #category : #classifying }
PackageManager class >> classify: aClassDefinition package: aPackageNameOrNil renamed: pairsOrNil against: aClass [
	"The same with the instance variables that only get another name, as ClassUpdate renamed has them."
	(aClassDefinition isKindOf: ClassDefinition) ifFalse: [ ^ InvalidArgument signal: 'classify:against: takes a ClassDefinition (ClassDefinitionReader read: aHeaderString)' ].
	aClassDefinition isExtension ifTrue: [ ^ InvalidArgument signal: 'an Extension header defines no class to classify' ].
	((Behavior isClass: aClass) and: [ (Behavior isMeta: aClass) not ]) ifFalse: [ ^ InvalidArgument signal: 'a header is classified against a class' ].
	^ self request: #classify:package:renamed:against: withArguments: { aClassDefinition. aPackageNameOrNil isNil ifTrue: [ nil ] ifFalse: [ aPackageNameOrNil asSymbol ]. ClassUpdate renamedPairs: pairsOrNil. aClass }
]

{ #category : #'accessing classes' }
PackageManager class >> versionOf: aClass [
	"The number of aClass among the versions of its name (ADR-021 C.5, §28.6.6; a request): 1 for a
	class the image was built with or the manager defined, n + 1 for the new version of a class of
	version n."
	((Behavior isClass: aClass) and: [ (Behavior isMeta: aClass) not ]) ifFalse: [ ^ InvalidArgument signal: 'versionOf: takes a class' ].
	^ self request: #versionOf: with: aClass
]

{ #category : #'accessing classes' }
PackageManager class >> objectsOfPackages: someNames [
	"A request: how many objects exist of each class of the packages someNames, { className. count } for each that has any, a former version's with its name's; a value, which has no identity, isn't counted. One walk of the whole memory, as the dry run of a header change that removes something; nothing changes."
	^ self request: #objectsOfPackages: with: (someNames collect: [ :each | each asSymbol ]) asArray asReadOnlyCopy
]

{ #category : #'accessing classes' }
PackageManager class >> classStateOf: aClassName [
	"A request: the state of the class bound to aClassName as the change journal writes a prior state (priorStateOfClass:, ChangeJournal textOfState:) — its deciding parts, 'absent' for none —, the base a class pane names with the comment (slice WS-MV2; ADR-035 K.3): a save expecting the class's entry { 'class <name>'. state. comment } is refused stale by my turn when either is no longer the class's (apply:…expecting:)."
	^ self request: #classStateOf: with: aClassName asSymbol
]

{ #category : #'accessing classes' }
PackageManager class >> isRetired: aClass [
	"Whether aClass is retired, C.5's rule as written (ADR-021 C.5, C.6; §28.6.6): its name is not
	bound to it — a former version whose name a new version rebound, a removed class, and also a
	class defined at run time and never bound (ValueClass named:'s, an abandoned definition) —,
	the rule ToolSession >> isRetiredClass: applies for the browser. A read of protected metadata,
	no request."
	((Behavior isClass: aClass) and: [ (Behavior isMeta: aClass) not ]) ifFalse: [ ^ InvalidArgument signal: 'isRetired: takes a class' ].
	^ (Smalltalk at: (Behavior nameOf: aClass) asSymbol ifAbsent: [ nil ]) ~~ aClass
]

{ #category : #'accessing packages' }
PackageManager class >> classNamesInPackage: aSymbol [
	"The names of the classes bound to their names whose package is aSymbol, sorted, as a
	read-only Array of Symbols (a request; a class created into a run-time package is among
	them, ADR-021 C.6)."
	^ self request: #classNamesInPackage: with: aSymbol asSymbol
]

{ #category : #'retired index' }
PackageManager class >> classesOfPackage: aSymbolOrNil [
	"The classes of the package aSymbolOrNil names — nil: the classes declared at run time without
	one — as a read-only { held. live. retired } (a request; slice WS-K46, ADR-021 C.5, C.6): held
	whether the registry holds the package; live the classes bound to their names whose package it
	is, each a read-only { class. version }; retired its retired versions — a version a new one
	replaced, a removed class, a class declared at run time and never bound —, each a read-only
	{ class. name. superclass. kind. category. version. identityHash } read once — when the manager
	retired the class, or at its package's first listing after a walk found it —, from the retired
	index (the class comment). The browser's classes pane and
	list_classes list them (ToolSession >> classes:id:) without visiting a retired version."
	^ self request: #classesOfPackage: with: (aSymbolOrNil == nil ifTrue: [ nil ] ifFalse: [ aSymbolOrNil asSymbol ])
]

{ #category : #'retired index' }
PackageManager class >> packageCensus [
	"Every package the image's classes name or the registry holds, as a read-only Array of read-only
	{ package. live. retired. held } (a request; slice WS-K46): the package's Symbol, nil for the
	classes declared at run time without one; how many of its classes are bound to their names;
	how many retired versions it has, from the retired index; whether the registry holds it.
	code.packages counts from it without visiting a retired version."
	^ self request: #packageCensus
]

{ #category : #'retired index' }
PackageManager class >> retiredRowOf: aClass version: anInteger [
	"A retired class's row in the retired index, read-only: { class. name. superclass. kind.
	category. version. identityHash } — its defined name (Behavior nameOf:), superclass, kind
	(#identity, #value, #abstract; kindOf:), category (a Symbol or nil), anInteger, its number among
	the versions of its name, and its identity hash —, read from its own state, never by a message
	its class side may override but identityHash's (ADR-035's notes of slice WS-K44, what remains).
	A retired version changes no more (C.5: the tools change the class bound to a name), and a
	change made to one directly advances the epoch, which builds the index again: the row stays its
	class's (slice WS-K46)."
	^ {
		aClass.
		(Behavior nameOf: aClass) asSymbol.
		Behavior superclassOf: aClass.
		self kindOf: aClass.
		Behavior categoryOf: aClass.
		anInteger.
		aClass identityHash } asReadOnlyCopy
]

{ #category : #'retired index' }
PackageManager class >> retiredIndexBuilds [
	"How many walks of the image's linked classes have built the retired index in this session (a
	request): the first listing's, and one after every modification the manager did not make itself
	or could not account for. For the tests, which tell an index maintained in place from one built
	again, and for the notes (slice WS-K46)."
	^ self request: #retiredIndexBuilds
]

{ #category : #'retired index' }
PackageManager class >> retiredRowsRead [
	"How many retired classes' rows the manager read in this session (a request): one when it
	retires a class, one for a class a walk entered at its package's first listing after the walk,
	none at a listing after that. For the tests, which tell rows kept from rows read again (the
	review of slice WS-K46)."
	^ self request: #retiredRowsRead
]

{ #category : #'accessing packages' }
PackageManager class >> packageNames [
	"The names of the packages the registry holds, sorted, as a read-only Array of Symbols (a request)."
	^ self request: #packageNames
]

{ #category : #'accessing packages' }
PackageManager class >> packageOfCategory: aCategoryOrNil [
	"The package that an extension category names, a Symbol, the longest of the registry that fits, or nil (a request; Package class >> nameInCategory:known:). For one category; for those of a class ask once for all, packagesOfCategories:."
	^ self request: #packageOfCategory: with: aCategoryOrNil
]

{ #category : #'accessing packages' }
PackageManager class >> classesExtendedBy: aPackageName [
	"The names of the classes, bound to them, that have a method in a category beginning with the star and aPackageName, sorted, a read-only Array of Symbols (a request): those that the package's export has
	to look at, among them some whose category names a package with a longer name, or has lost its last method."
	^ self request: #classesExtendedBy: with: aPackageName
]

{ #category : #'accessing packages' }
PackageManager class >> packagesOfCategories: someCategories [
	"packageOfCategory: for each of someCategories, a read-only Array in their order (one request)."
	^ self request: #packagesOfCategories: with: someCategories asArray asReadOnlyCopy
]

{ #category : #'accessing packages' }
PackageManager class >> methodsNamingPackage: aPackageName [
	"{ class. side. selector } of every method whose extension category names the package aPackageName, a read-only Array (one request)."
	^ self request: #methodsNamingPackage: with: aPackageName asString
]

{ #category : #'accessing packages' }
PackageManager class >> packageNamed: aSymbol [
	"The registry's Package record of the package aSymbol names — lowered from its manifest, or
	made when it was defined at run time — or nil (a request)."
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

{ #category : #'selector index' }
PackageManager class >> implementorsOf: aSymbol [
	"The classes bound to their names whose own method dictionary holds the selector aSymbol, as a
	read-only Array of read-only { className. side } pairs — side #instance for the class, #class for
	its metaclass —, sorted by name, the instance side first (ADR-022 J row 7; slice WS-E9.1): a
	request answered from the selector index, exact at the turn that answers it (the class comment).
	A retired class — a former version, a removed class — implements nothing here: its name finds
	another class or none. InvalidArgument for anything but a Symbol; refused before effect inside a
	transaction, as every request (TransactionEffectError, ADR-019 H.4)."
	aSymbol isSymbol ifFalse: [ ^ InvalidArgument signal: 'implementorsOf: takes a selector, a Symbol' ].
	^ self request: #implementorsOf: with: aSymbol
]

{ #category : #'selector index' }
PackageManager class >> sendersOf: aSymbol [
	"The methods of the classes bound to their names whose literal frame, or the literal frame of one
	of their blocks (nested ones included), holds the Symbol aSymbol — a selector they send, or the
	Symbol they push, perform: #foo, which the frame does not tell apart —, as a read-only Array of
	read-only { className. side. selector } triples sorted by name, side and selector (ADR-022 J row
	7; slice WS-E9.1): a request, the index's methods walked in the turn that answers it
	(CompiledMethod >> literals, ADR-021 B.2). A Symbol inside an array literal (#(#a #b)) is data and
	not looked into; a send the compiler inlines (ifTrue: with a literal block) or makes with the
	instruction sendSpecial (+, =, ==, ...) names no literal, so its senders are not found here —
	ToolSession >> selectorKindOf: names those selectors. InvalidArgument for anything but a Symbol;
	refused before effect inside a transaction."
	aSymbol isSymbol ifFalse: [ ^ InvalidArgument signal: 'sendersOf: takes a selector, a Symbol' ].
	^ self request: #sendersOf: with: aSymbol
]

{ #category : #'selector index' }
PackageManager class >> selectorIndexBuilds [
	"How many walks of the image have built the selector index in this session (a request): the
	first query's, and one after every modification the manager did not make itself or could not
	account for (the class comment). For the tests, which tell an index maintained in place from one
	built again, and for the notes."
	^ self request: #selectorIndexBuilds
]

{ #category : #constants }
PackageManager class >> walkAttempts [
	"How many times a walk of the image — the index's build, a senders walk — is repeated when the
	code-modification epoch moved during it: the third that meets a modification answers what it
	read, the index left to be built again by the next query."
	^ 3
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
	Actor current == Service ifTrue: [ ^ self error: 'a request to PackageManager from one of its own turns cannot complete: apply the change from another process' ].
	^ (Service request: aSymbol withArguments: anArray) value
]

{ #category : #compiling }
PackageManager class >> compiledAll: triples definition: aClassDefinition superclass: aClass policy: aSymbol [
	"The compile of a class definition's or a new version's methods (ADR-021 C.3, C.5, B.5): each
	{ side. source. category } triple compiled against aClassDefinition under aClass by
	compiled:definition:superclass:policy:, in input order — by one plain parallelCollect: from
	parallelCompileThreshold methods on, as the fixpoint compiles a package (the block captures
	this class, the definition and the policy, values, and the superclass, shared metadata: it
	takes no plan, ADR-013), serially below."
	triples size >= self parallelCompileThreshold ifFalse: [
		^ triples collect: [ :triple | self compiled: triple definition: aClassDefinition superclass: aClass policy: aSymbol ] ].
	^ triples parallelCollect: [ :triple | self compiled: triple definition: aClassDefinition superclass: aClass policy: aSymbol ]
]

{ #category : #compiling }
PackageManager class >> compiled: aTriple definition: aClassDefinition superclass: aClass policy: aSymbol [
	"One method of a class not defined yet, compiled in the image: the source of aTriple — { side.
	source. category } — parsed and compiled against the class's synthetic context (ScopeAnalyser
	forDefinition:superclass:meta:, the class side for #class) under the temporaries policy
	aSymbol, verified, and answered as a value: the MethodModel, or { the selector or nil. the
	failure's text } as a read-only Array. Installs nothing."
	| scope var node |
	scope := ScopeAnalyser forDefinition: aClassDefinition superclass: aClass meta: (aTriple at: 1) == #class.
	node := nil.
	^ [ node := Parser parseMethod: (aTriple at: 2).
		(CodeGenerator context: scope policy: aSymbol) compileMethod: node ]
		on: Error
		do: [ :error |
			error return: (Array
				with: (node isNil ifTrue: [ nil ] ifFalse: [ node selector ])
				with: ((error isKindOf: CompileError) ifTrue: [ error messageText asString ] ifFalse: [ (Behavior nameOf: error class) asString , ': ' , error messageText asString ])) asReadOnlyCopy ]
]

{ #category : #classifying }
PackageManager class >> kindOf: aClass [
	"The kind a header gives the class: #identity, #value (a value class with a descriptor) or
	#abstract (a value class without one)."
	(Behavior isValueClass: aClass) ifFalse: [ ^ #identity ].
	^ (Behavior valueDescriptorOf: aClass) isNil ifTrue: [ #abstract ] ifFalse: [ #value ]
]

{ #category : #classifying }
PackageManager class >> shapeOfType: aType [
	"The instance shape a header's #type gives, in Behavior >> instanceShape's vocabulary (slice
	WS-E8.4): #normal and #variable are #pointers — the heap does not tell them apart —,
	#variableByte is #bytes, #variableWord #words, and #immediate, #weak, #ephemeron and
	#compiledMethod are themselves — #weak, the heap's weak format, under the collector's weak policy
	since slice WS-W2.1 (ADR-023 B.2), #ephemeron the heap's ephemeron format since slice WS-W2.2
	(D.1)."
	(#(#normal #variable) includes: aType) ifTrue: [ ^ #pointers ].
	aType == #variableByte ifTrue: [ ^ #bytes ].
	aType == #variableWord ifTrue: [ ^ #words ].
	^ aType
]

{ #category : #classifying }
PackageManager class >> definableTypesOf: aKind [
	"The #type values Behavior primDefine: accepts for a class of aKind (ADR-021's notes of slice
	A11.1): #normal, #variable, #variableByte, #variableWord and, since slice WS-W2.1 gave the
	collector its weak policy, #weak for an identity class — one without named instance variables,
	its own or inherited (ADR-023 A.6) —, and since slice WS-W2.2 gave the heap ephemerons,
	#ephemeron — its named instance variables the key and the value part (D.1) —; #normal for a
	value class. A class whose superclass is WeakArray or Ephemeron is refused whatever its type,
	neither taking a subclass in M8 (ADR-023 A.6; slice WS-W1.1)."
	^ aKind == #identity
		ifTrue: [ #(#normal #variable #variableByte #variableWord #weak #ephemeron) ]
		ifFalse: [ #(#normal) ]
]

{ #category : #classifying }
PackageManager class >> isKernelPackage: aPackageNameOrNil [
	"Whether a class of the package is the kernel's, whose header changes only in its comment
	and category and which is never removed (ADR-021 C.4, C.6): Kernel-*, System and SUnit."
	aPackageNameOrNil isNil ifTrue: [ ^ false ].
	^ (aPackageNameOrNil asString beginsWith: 'Kernel-') or: [ #(#System #SUnit) includes: aPackageNameOrNil asSymbol ]
]

{ #category : #classifying }
PackageManager class >> superclassNameOf: aClass [
	| superclass |
	superclass := Behavior superclassOf: aClass.
	^ superclass == nil ifTrue: [ nil ] ifFalse: [ (Behavior nameOf: superclass) asSymbol ]
]

{ #category : #classifying }
PackageManager class >> instanceVariablesOf: aClass [
	"The instance variables a header declares for the class: an identity class's own, none for a
	value class (a value declares its slots as #fields)."
	(Behavior isValueClass: aClass) ifTrue: [ ^ Array new: 0 ].
	^ ((Behavior instanceVariableNamesOf: aClass) collect: [ :each | each asSymbol ]) asArray
]

{ #category : #classifying }
PackageManager class >> fieldsOf: aClass [
	"The fields a header declares for the class: a value class's own, an abstract one's too, as
	Symbols — the inherited ones are its superclasses' —; none for an identity class."
	(Behavior isValueClass: aClass) ifFalse: [ ^ Array new: 0 ].
	^ ((Behavior instanceVariableNamesOf: aClass) collect: [ :each | each asSymbol ]) asArray
]

{ #category : #classifying }
PackageManager class >> equalityKeyOf: aClass [
	"The key fields of a value class, the inherited ones among them, as its descriptor has them;
	none for an identity or abstract value class."
	| descriptor |
	descriptor := (Behavior isValueClass: aClass) ifTrue: [ Behavior valueDescriptorOf: aClass ] ifFalse: [ nil ].
	descriptor isNil ifTrue: [ ^ Array new: 0 ].
	^ (descriptor equalityKeyNames collect: [ :each | each asSymbol ]) asArray
]

{ #category : #classifying }
PackageManager class >> layoutAdviceOf: aClass [
	"Why the objects of aClass keep the variables they have, whatever a header says, and what to do
	instead, or nil where they take a change (§28.3, D274): a subclass of RemoteObject does not, since
	other nodes and homes hold its objects, or records of them, with the variables they have now. The
	text stands in the pragma of the class-side method layoutAdvice of the nearest class up the line,
	RemoteObject's own where no extension says another. The method is read and never run: a class side
	is a program's, and I run nothing of it in my turn."
	| line texts |
	line := Behavior withAllSuperclassesOf: aClass.
	(line anySatisfy: [ :each | each == RemoteObject ]) ifFalse: [ ^ nil ].
	texts := (line collect: [ :each | self layoutAdviceIn: (Behavior methodOf: (Behavior classOf: each) at: #layoutAdvice) ]) reject: [ :each | each isNil ].
	^ 'the objects of ', (Behavior nameOf: aClass) asString, ' ', texts first
]

{ #category : #classifying }
PackageManager class >> layoutAdviceIn: aMethodOrNil [
	"The String of aMethodOrNil's pragma layoutAdvice:, or nil."
	aMethodOrNil isNil ifTrue: [ ^ nil ].
	aMethodOrNil pragmas do: [ :each |
		(each key == #layoutAdvice: and: [ (SystemChange isPlainText: each value first) and: [ each value first notEmpty ] ])
			ifTrue: [ ^ each value first asString ] ].
	^ nil
]

{ #category : #classifying }
PackageManager class >> layoutChangeOf: aClass to: someNames renamed: pairsOrNil [
	"What becomes of a header that gives aClass, an ordinary class of no kernel package, the own instance
	variables someNames and changes nothing else that its descriptor depends on (§28.3, D274), where
	pairsOrNil are the variables that only get another name (ClassUpdate renamed): { kind. reason. changes }.
	#layoutChanging, nil and the VariableChanges: the class and the objects that exist get them together.
	Otherwise the reason says what stands in the way and what to do instead, with #refused where no version
	of the class could have them, or where nobody has said whether a variable that comes is one that goes
	(the changes are open then), and #descriptorChanging where a new version may. Behavior class >>
	privateReshape: has the last word: it knows the classes too that no list of subclasses names."
	| old new changes |
	(Behavior isValueClass: aClass) ifTrue: [ ^ { #descriptorChanging. nil. nil } ].
	(#(#pointers #ephemeron) includes: (Behavior instanceShapeOf: aClass)) ifFalse: [
		^ { #refused. 'the objects of ', (Behavior nameOf: aClass) asString, ' have indexed contents alone, by its #type, and no named variables'. nil } ].
	old := self instanceVariablesOf: aClass.
	new := (someNames collect: [ :each | each asSymbol ]) asArray.
	(self clashIn: aClass of: (new reject: [ :each | old includes: each ])) ifNotNil: [ :text | ^ { #refused. text. nil } ].
	(self mistakeIn: (pairsOrNil ifNil: [ #() ]) from: old to: new of: aClass) ifNotNil: [ :text | ^ { #refused. text. nil } ].
	changes := VariableChanges of: (Behavior nameOf: aClass) from: old to: new renamed: pairsOrNil.
	(self obstacleIn: aClass to: changes) ifNotNil: [ :text | ^ { #descriptorChanging. text. nil } ].
	^ changes isOpen ifTrue: [ { #refused. self textOfOpen: changes. changes } ] ifFalse: [ { #layoutChanging. nil. changes } ]
]

{ #category : #classifying }
PackageManager class >> textOfOpen: changes [
	"Why nothing happens before somebody says whether a variable that comes is one that goes, and what
	to send then, word for word."
	| old new one most |
	old := changes removed first asString.
	new := changes added first asString.
	one := changes removed size = 1.
	most := changes held ifNotNil: [ :held | held inject: 0 into: [ :max :each | max max: each ] ].
	^ changes className asString, ' loses ', (VariableChanges textOfNames: changes removed), ' and gets ', (VariableChanges textOfNames: changes added)
		, ', and nobody has said whether one of them is the same under another name. If `', new, '` is the new name of `', old, '`, send this again with "renamed": {"', old, '": "', new, '"} (a ClassUpdate: renamed: { #', old, ' -> #', new, ' }), and its values stay. If none is, with "renamed": {} (renamed: #()): then '
		, (VariableChanges textOfNames: changes removed), (one ifTrue: [ ' goes' ] ifFalse: [ ' go' ])
		, ((most isNil or: [ most > 0 ])
			ifTrue: [ one ifTrue: [ ' with the values in it' ] ifFalse: [ ' with the values in them' ] ]
			ifFalse: [ ', and no object has a value there' ])
]

{ #category : #classifying }
PackageManager class >> textOfLosses: somePairs [
	"Why values don't go before somebody has said that they may, and what to send then, word for word.
	somePairs are { name. count } (VariableChanges lossesBeyond:)."
	^ (VariableChanges textOfLosses: somePairs)
		, ((somePairs size = 1 and: [ (somePairs first at: 2) = 1 ])
			ifTrue: [ ', and it goes with the variable. Tell the user. If it may go,' ]
			ifFalse: [ ', and they go with the ', (somePairs size = 1 ifTrue: [ 'variable' ] ifFalse: [ 'variables' ]), '. Tell the user. If they may go,' ])
		, ' send this again with "removed": {', (self textOfPairs: somePairs format: [ :name :count | '"', name, '": ', count ])
		, '} (a ClassUpdate: removed: { ', (self textOfPairs: somePairs format: [ :name :count | '#', name, ' -> ', count ]), ' })'
]

{ #category : #classifying }
PackageManager class >> textOfPairs: somePairs format: aBlock [
	"What aBlock makes of each name and count, both Strings, separated by commas."
	^ somePairs inject: '' into: [ :text :pair |
		(text isEmpty ifTrue: [ '' ] ifFalse: [ text, ', ' ]), (aBlock value: (pair at: 1) asString value: ((pair at: 2) ifNil: [ 0 ]) printString) ]
]

{ #category : #classifying }
PackageManager class >> renamedEntries: pairsOrNil of: aClass [
	"What a layout change (Behavior class >> privateReshape:) says in #renamed of aClass's variables."
	^ ((pairsOrNil ifNil: [ #() ]) collect: [ :pair | { aClass. pair at: 1. pair at: 2 } ]) asArray
]

{ #category : #classifying }
PackageManager class >> mistakeIn: pairs from: old to: new of: aClass [
	"Why the variables old and new of aClass don't have the other names that pairs says, as a sentence, or nil."
	pairs do: [ :pair |
		(old includes: (pair at: 1)) ifFalse: [ ^ (Behavior nameOf: aClass) asString, ' itself has no variable ', (pair at: 1) asString, ' that could get another name' ].
		(new includes: (pair at: 2)) ifFalse: [ ^ 'the header doesn''t have ', (pair at: 2) asString, ', the new name of ', (pair at: 1) asString ].
		(pair at: 1) == (pair at: 2) ifTrue: [ ^ (pair at: 1) asString, ' -> ', (pair at: 2) asString, ' is no other name' ].
		((old includes: (pair at: 2)) and: [ (pairs anySatisfy: [ :each | (each at: 1) == (pair at: 2) ]) not ])
			ifTrue: [ ^ (Behavior nameOf: aClass) asString, ' has a variable ', (pair at: 2) asString, ' already, whose contents would be lost if ', (pair at: 1) asString, ' got its name: take ', (pair at: 2) asString, ' away in a change before, or say with a pair of its own what it is called then' ].
		(pairs count: [ :each | (each at: 1) == (pair at: 1) or: [ (each at: 2) == (pair at: 2) ] ]) = 1
			ifFalse: [ ^ 'a variable gets one other name, and no two get the same: ', (pair at: 1) asString, ' -> ', (pair at: 2) asString ] ].
	^ nil
]

{ #category : #classifying }
PackageManager class >> clashIn: aClass of: someNames [
	"Which class above or below aClass has an instance variable of someNames already, as a sentence, or
	nil. Below it only the classes count that are bound to their names: nobody can edit another."
	| name |
	name := (Behavior nameOf: aClass) asString.
	someNames do: [ :each |
		(Behavior withAllSuperclassesOf: (Behavior superclassOf: aClass)) do: [ :class |
			(self class: class declares: each) ifTrue: [
				^ name, ' has the variable ', each asString, ' already, from ', (Behavior nameOf: class) asString, ' above it' ] ].
		(Behavior allSubclassesOf: aClass) do: [ :class |
			((self class: class declares: each) and: [ self isBound: class ]) ifTrue: [
				^ 'the class ', (Behavior nameOf: class) asString, ' below ', name, ' has a variable ', each asString, ' of its own: give the new one another name' ] ] ].
	^ nil
]

{ #category : #classifying }
PackageManager class >> classSideClashIn: aClass with: aDefinition [
	"Which class above or below aClass has a class-side variable that does not go together with a class
	variable that aDefinition adds, as a sentence, or nil: no image can be built from sources with both.
	A class variable has its name alone among those of the line. With a class-side instance variable of
	another class it may share it where the forms agree (classSideNamesAgree:with:variableAbove:). Below
	aClass only the classes count that are bound to their names."
	| name |
	name := (Behavior nameOf: aClass) asString.
	aDefinition classVariables do: [ :each |
		(self class: aClass declaresClassVariable: each name) ifFalse: [
			(self class: aClass declaresOnItsClassSide: each name) ifTrue: [
				^ name, ' has the class-side instance variable ', each name asString, ' already (#classInstVars): give the class variable another name' ].
			(Behavior withAllSuperclassesOf: (Behavior superclassOf: aClass)) do: [ :class |
				(self class: class declaresClassVariable: each name) ifTrue: [
					^ name, ' has the class variable ', each name asString, ' already, from ', (Behavior nameOf: class) asString, ' above it' ].
				((self class: class declaresOnItsClassSide: each name)
					and: [ (self classSideNamesAgree: each form with: (self classSideFormOf: each name in: class) variableAbove: false) not ])
						ifTrue: [ ^ self textOfClash: each name in: class where: ' above ' of: name ] ].
			(Behavior allSubclassesOf: aClass) do: [ :class |
				(self isBound: class) ifTrue: [
					(self class: class declaresClassVariable: each name) ifTrue: [
						^ 'the class ', (Behavior nameOf: class) asString, ' below ', name, ' has a class variable ', each name asString, ' of its own: give the new one another name' ].
					((self class: class declaresOnItsClassSide: each name)
						and: [ (self classSideNamesAgree: each form with: (self classSideFormOf: each name in: class) variableAbove: true) not ])
							ifTrue: [ ^ self textOfClash: each name in: class where: ' below ' of: name ] ] ] ] ].
	^ nil
]

{ #category : #classifying }
PackageManager class >> classSideNamesAgree: aVariableForm with: aSlotForm variableAbove: aBoolean [
	"Whether a class variable and a class-side instance variable of one name may stand in two classes of
	one line, the class variable in the upper one or not: mt_core's class_object::class_side_names_agree,
	the one rule for the image builder, a definition at run time and a header change. On a class side the
	name means the slot, and the compiler goes by the class variable's form, so both or none has a
	facility (local, dynamic, once) behind it; with the class variable in the lower class none has."
	| variable slot |
	variable := ScopeAnalyser facilityForms includes: aVariableForm.
	slot := ScopeAnalyser facilityForms includes: aSlotForm.
	^ aBoolean ifTrue: [ variable == slot ] ifFalse: [ (variable or: [ slot ]) not ]
]

{ #category : #classifying }
PackageManager class >> textOfClash: aSymbol in: aClass where: aString of: aName [
	"The sentence for a class-side instance variable aSymbol of aClass, which lies where aString says from
	the class aName, that gets a class variable of the name."
	^ 'the class ', (Behavior nameOf: aClass) asString, aString, aName, ' has the class-side instance variable ', aSymbol asString, ' (#classInstVars), and a class variable of this name does not go together with it where one of them is local, dynamic or once: give the new one another name'
]

{ #category : #classifying }
PackageManager class >> classSideFormOf: aSymbol in: aClass [
	"The form that the header of aClass gives its class-side variable aSymbol."
	^ ScopeAnalyser formOf: aSymbol asSymbol in: (Behavior classSideDeclarationsOf: aClass)
]

{ #category : #classifying }
PackageManager class >> class: aClass declaresClassVariable: aSymbol [
	"Whether aSymbol names a class variable that aClass itself declares."
	^ (Behavior classVariableNamesOf: aClass) anySatisfy: [ :each | each asSymbol == aSymbol asSymbol ]
]

{ #category : #classifying }
PackageManager class >> class: aClass declaresOnItsClassSide: aSymbol [
	"Whether aSymbol names a class-side instance variable that aClass itself declares."
	^ (Behavior instanceVariableNamesOf: (Behavior classOf: aClass)) anySatisfy: [ :each | each asSymbol == aSymbol asSymbol ]
]

{ #category : #classifying }
PackageManager class >> obstacleIn: aClass to: changes [
	"Why the objects of aClass that exist can't take the VariableChanges changes, as a sentence that says
	what to do instead, or nil."
	| name added lost |
	name := (Behavior nameOf: aClass) asString.
	added := changes added.
	lost := changes removed, (changes renamed collect: [ :pair | pair at: 1 ]).
	(Behavior withAllSubclassesOf: aClass) do: [ :class |
		(self isBound: class) ifTrue: [
			(ExceptionEscapeSchema for: class) notNil ifTrue: [
				^ (class == aClass and: [ lost isEmpty and: [ added isEmpty not ] ])
					ifTrue: [ 'the escape schema of ', name, ' accounts for every variable it has: name ', (self textOfNames: added), ' in its #fields or #omitting too' ]
					ifFalse: [ 'the escape schema of ', (Behavior nameOf: class) asString, (class == aClass ifTrue: [ '' ] ifFalse: [ ', a class below ', name, ',' ]), ' accounts for every variable it has, in their order' ] ].
			((self projectionOf: class) ifNil: [ #() ] ifNotNil: [ :projection | projection at: 1 ]) do: [ :field |
				(lost includes: (field at: 1)) ifTrue: [
					^ 'the export projection of ', (Behavior nameOf: class) asString, ' names ', (field at: 1) asString, ': take it out of the projection first' ] ] ] ].
	^ nil
]

{ #category : #classifying }
PackageManager class >> class: aClass declares: aSymbol [
	"Whether aSymbol names an instance variable that aClass itself declares."
	^ (Behavior instanceVariableNamesOf: aClass) anySatisfy: [ :each | each asSymbol == aSymbol ]
]

{ #category : #classifying }
PackageManager class >> namesAddedBy: aDefinition to: aClass [
	"The names of the instance variables and the class variables that aClass itself has in aDefinition and not today, each once."
	| names |
	names := OrderedCollection new.
	aDefinition slotNames do: [ :each | (self class: aClass declares: each asSymbol) ifFalse: [ names add: each asSymbol ] ].
	aDefinition classVariableNames do: [ :each |
		((Behavior classVariableNamesOf: aClass) anySatisfy: [ :name | name asSymbol == each asSymbol ]) ifFalse: [
			(names includes: each asSymbol) ifFalse: [ names add: each asSymbol ] ] ].
	^ names asArray
]

{ #category : #classifying }
PackageManager class >> meaningOf: aSymbol in: aScope [
	"What aSymbol means in a method of the class that the ScopeAnalyser aScope describes: { 'instance variable'. nil }, { 'class variable'. the name of the class that declares it } or { 'global'. nil }."
	(aScope instanceVariables includes: aSymbol) ifTrue: [ ^ { 'instance variable'. nil } ].
	^ (aScope classVariableNamed: aSymbol)
		ifNil: [ { 'global'. nil } ]
		ifNotNil: [ :variable | { 'class variable'. variable className } ]
]

{ #category : #classifying }
PackageManager class >> namesBoundIn: aModel [
	"The names of the class variables and the globals that the MethodModel or BlockModel aModel refers to, its blocks included."
	| names |
	names := OrderedCollection new.
	aModel literals do: [ :each | (each isKindOf: BindingReference) ifTrue: [ names add: each name ] ].
	aModel blocks do: [ :each | names addAll: (self namesBoundIn: each) ].
	^ names asArray
]

{ #category : #classifying }
PackageManager class >> textOfMethod: aSelector in: aBehavior [
	"Foo>>bar or Foo class>>bar."
	^ (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asString, ((Behavior isMeta: aBehavior) ifTrue: [ ' class>>' ] ifFalse: [ '>>' ]), aSelector asString
]

{ #category : #classifying }
PackageManager class >> isBound: aClass [
	"Whether the name of aClass is bound to it: a class somebody can edit, none that was removed, replaced or never bound. Asked of the globals, so that my own turn may ask it."
	^ (Smalltalk at: (Behavior nameOf: aClass) asSymbol ifAbsent: [ nil ]) == aClass
]

{ #category : #classifying }
PackageManager class >> textOfNames: someNames [
	"alpha; alpha and beta; alpha, beta and gamma."
	| names |
	names := (someNames collect: [ :each | each asString ]) asArray.
	^ [ :builder |
		names doWithIndex: [ :each :index |
			index = 1 ifFalse: [ builder nextPutAll: (index = names size ifTrue: [ ' and ' ] ifFalse: [ ', ' ]) ].
			builder nextPutAll: each ].
		builder contents ] value: StringBuilder new
]

{ #category : #classifying }
PackageManager class >> equalityKeyOfDefinition: aDefinition superclass: aClassOrNil [
	"The key fields a class of aDefinition under aClassOrNil has (§1.7.1): the header's
	#equalityKey, else every representation field in declaration order, the inherited ones first;
	none for a definition of an identity or abstract value class, as equalityKeyOf: answers."
	aDefinition kind == #value ifFalse: [ ^ Array new: 0 ].
	aDefinition equalityKey isNil ifFalse: [ ^ aDefinition equalityKey asArray ].
	^ self allFieldsOfDefinition: aDefinition superclass: aClassOrNil
]

{ #category : #classifying }
PackageManager class >> allFieldsOfDefinition: aDefinition superclass: aClassOrNil [
	"The representation fields a value class of aDefinition under aClassOrNil has, as Symbols in
	declaration order: aClassOrNil's, then the header's own."
	| inherited |
	inherited := aClassOrNil == nil
		ifTrue: [ #() ]
		ifFalse: [ (Behavior allInstanceVariableNamesOf: aClassOrNil) collect: [ :each | each asSymbol ] ].
	^ inherited asArray , aDefinition fields asArray
]

{ #category : #constants }
PackageManager class >> fieldConstraintNames [
	"The vocabulary of a header's #constraints (§1.9.2; mt_values::Constraint)."
	^ #(#number #integer #text #value #identity)
]

{ #category : #classifying }
PackageManager class >> valueProblemsOf: aDefinition superclass: aClass [
	"What the runtime would reject in the declaration of a value class under aClass, as { property.
	text } pairs with the boot planner's texts: an #equalityKey entry that names no field of the
	class, its own or inherited (§1.7.1), a constraint outside the vocabulary (§1.9.2)."
	| problems known name |
	problems := OrderedCollection new.
	aDefinition isValueClass ifFalse: [ ^ problems ].
	name := aDefinition name asString.
	known := self allFieldsOfDefinition: aDefinition superclass: aClass.
	(aDefinition equalityKey ifNil: [ #() ]) do: [ :each |
		(known includes: each) ifFalse: [
			problems add: (Array with: #equalityKey with: '#equalityKey entry #', each asString, ' is not a declared field of ', name, ', its own or inherited') ] ].
	aDefinition constraints do: [ :each |
		(self fieldConstraintNames includes: each value asSymbol) ifFalse: [
			problems add: (Array with: #constraints with: '#constraints entry #', each key asString, ' of ', name, ' has the unsupported constraint #', each value asString, ' (#number, #integer, #text, #value or #identity)') ] ].
	^ problems
]

{ #category : #classifying }
PackageManager class >> constraintsOf: aClass [
	"The constraints a header declares for the class: those of a value class's own fields, an abstract
	one's too, as { field. constraint } pairs sorted by field. An inherited field's is its
	superclass's."
	| constraints own pairs |
	constraints := Behavior fieldConstraintsOf: aClass.
	constraints isNil ifTrue: [ ^ Array new: 0 ].
	own := self fieldsOf: aClass.
	pairs := OrderedCollection new.
	(Behavior allInstanceVariableNamesOf: aClass) with: constraints do: [ :field :constraint |
		(constraint isNil not and: [ own includes: field asSymbol ]) ifTrue: [
			pairs add: (Array with: field asSymbol with: constraint asSymbol) ] ].
	^ self sortedPairs: pairs
]

{ #category : #classifying }
PackageManager class >> constraintsOfDefinition: aClassDefinition [
	^ self sortedPairs: (aClassDefinition constraints collect: [ :each | Array with: each key asSymbol with: each value asSymbol ])
]

{ #category : #classifying }
PackageManager class >> domainOf: aClass [
	"The privileged equality domain of a value class (§1.8), nil for every other class."
	| descriptor |
	descriptor := (Behavior isValueClass: aClass) ifTrue: [ Behavior valueDescriptorOf: aClass ] ifFalse: [ nil ].
	^ (descriptor notNil and: [ descriptor domain isSymbol ]) ifTrue: [ descriptor domain ] ifFalse: [ nil ]
]

{ #category : #classifying }
PackageManager class >> schemaOf: aClass [
	"The escape schema the class established (ExceptionEscapeSchema for:) as { tag. delivery.
	fields. omissions. causal limit. resumption kind. summary } with { name. kind }, { name. default }
	and { name. alternative } pairs, or nil."
	| schema |
	schema := ExceptionEscapeSchema for: aClass.
	schema isNil ifTrue: [ ^ nil ].
	^ {
		schema tagName asSymbol.
		schema delivery isNil ifTrue: [ nil ] ifFalse: [ schema delivery asSymbol ].
		(schema fields collect: [ :each | Array with: (each at: 1) asSymbol with: (each at: 2) asSymbol ]) asArray.
		(schema omissions collect: [ :each | Array with: (each at: 1) asSymbol with: (each at: 2) ]) asArray.
		schema causalLimit.
		schema resumption.
		(schema summary collect: [ :each | Array with: (each at: 1) with: (each at: 2) ]) asArray }
]

{ #category : #classifying }
PackageManager class >> schemaOfDefinition: aClassDefinition [
	"The escape schema a header declares in schemaOf:'s shape, or nil."
	| schema |
	schema := aClassDefinition escapeSchema.
	schema isNil ifTrue: [ ^ nil ].
	^ {
		schema tag asSymbol.
		schema delivery isNil ifTrue: [ nil ] ifFalse: [ schema delivery asSymbol ].
		(schema fields collect: [ :each | Array with: each key asSymbol with: each value asSymbol ]) asArray.
		(schema omitting collect: [ :each | Array with: each key asSymbol with: each value ]) asArray.
		schema causalLimit.
		schema resumption isNil ifTrue: [ nil ] ifFalse: [ schema resumption asSymbol ].
		(schema summary collect: [ :each | Array with: each key asSymbol with: each value asSymbol ]) asArray }
]

{ #category : #classifying }
PackageManager class >> projectionOf: aClass [
	"The class's own export projection (ExportProjection for:; a kernel collection's built-in one
	is no declaration) as { fields. limits }, the limits sorted by name, or nil."
	| projection |
	projection := ExportProjection for: aClass.
	(projection isNil or: [ projection kernel notNil ]) ifTrue: [ ^ nil ].
	^ Array
		with: (projection fields collect: [ :each | Array with: (each at: 1) asSymbol with: (each at: 2) asSymbol ]) asArray
		with: (self sortedPairs: (projection limits collect: [ :each | Array with: each key asSymbol with: each value ]))
]

{ #category : #classifying }
PackageManager class >> projectionOfDefinition: aClassDefinition [
	"The export projection a header declares in projectionOf:'s shape, or nil."
	| projection |
	projection := aClassDefinition exportProjection.
	projection isNil ifTrue: [ ^ nil ].
	^ Array
		with: (projection fields collect: [ :each | Array with: each key asSymbol with: each value asSymbol ]) asArray
		with: (self sortedPairs: (projection limits collect: [ :each | Array with: each key asSymbol with: each value ]))
]

{ #category : #classifying }
PackageManager class >> sortedPairs: pairs [
	^ pairs asArray sorted: [ :a :b | (a at: 1) asString <= (b at: 1) asString ]
]

{ #category : #classifying }
PackageManager class >> declaredRulesOf: aClass [
	"name -> rule text of every class-side binding the class's generated initializeDeclaredBindings
	binds (ADR-021 F.1; mt_boot::plan::declared_bindings_source, which quotes each rule as the
	header writes it): the block of ProcessLocal fresh: and WriteOnce rule:, the value of
	default: — none for a default of nil, so local N and local N := nil read alike (ADR-021's
	notes of slice B6.3). Empty for a class without the method or its source."
	| rules method node |
	rules := Dictionary new.
	method := Behavior methodOf: (Behavior classOf: aClass) at: #initializeDeclaredBindings.
	(method isNil or: [ method sourceCode isNil ]) ifTrue: [ ^ rules ].
	node := [ Parser parseMethod: method sourceCode ] on: Error do: [ :error | error return: nil ].
	node isNil ifTrue: [ ^ rules ].
	node statements do: [ :statement |
		(statement isAssignmentNode and: [ statement value isSendNode and: [ statement value arguments size = 1 ] ]) ifTrue: [
			| argument rule |
			argument := statement value arguments first.
			rule := (argument isSendNode and: [ argument selector == #asSafeCallable ]) ifTrue: [ argument receiver ] ifFalse: [ argument ].
			(rule isLiteralNode and: [ rule kind == #nil ]) ifFalse: [
				rules at: statement variable name put: (Scanner textOf: method sourceCode from: rule start to: rule end) ] ] ].
	^ rules
]

{ #category : #classifying }
PackageManager class >> declarationsOf: names in: aClass rules: rules [
	"{ name. form. rule } of the class-side variables names — the form from the class side's
	declarations record (#constant without an entry), the rule from rules for a facility form."
	| forms |
	forms := Behavior classSideDeclarationsOf: aClass.
	^ (names collect: [ :each |
		| name pair form |
		name := each asSymbol.
		pair := forms detect: [ :entry | (entry at: 1) == name ] ifNone: [ nil ].
		form := pair isNil ifTrue: [ #constant ] ifFalse: [ pair at: 2 ].
		Array with: name with: form with: ((#(#local #dynamic #once) includes: form) ifTrue: [ rules at: name ifAbsent: [ nil ] ] ifFalse: [ nil ]) ]) asArray
]

{ #category : #classifying }
PackageManager class >> declarationsOfDefinition: aCollectionOfVariableDeclarations [
	"{ name. form. rule } of a header's class-side declarations, a rule of nil read as none (local N
	and local N := nil declare one facility)."
	^ (aCollectionOfVariableDeclarations collect: [ :each |
		Array with: each name asSymbol with: each form with: ((each rule isNil or: [ each rule trimmed = 'nil' ]) ifTrue: [ nil ] ifFalse: [ each rule ]) ]) asArray
]

{ #category : #classifying }
PackageManager class >> categoryOf: aClass [
	"The category as a header writes it, a String (behaviorCategory answers a Symbol), or nil."
	^ (Behavior categoryOf: aClass) isNil ifTrue: [ nil ] ifFalse: [ (Behavior categoryOf: aClass) asString ]
]

{ #category : #classifying }
PackageManager class >> liveSubclassNamesOf: aClass [
	"The names of the direct subclasses bound to their names, sorted: the subclasses a new version
	or a removal would leave under the retired class (a former version or a removed subclass, still
	linked, does not count)."
	^ (((Behavior subclassesOf: aClass) select: [ :each | (Smalltalk at: (Behavior nameOf: each) asSymbol ifAbsent: [ nil ]) == each ])
		collect: [ :each | (Behavior nameOf: each) asSymbol ]) asArray sorted: [ :a :b | a asString <= b asString ]
]

{ #category : #classifying }
PackageManager class >> hasSourcesOf: aClass [
	"Whether every method of the class and its metaclass but the generated
	initializeDeclaredBindings has its source (an image built with --no-sources keeps none): what
	the new-version workflow recompiles."
	(Array with: aClass with: (Behavior classOf: aClass)) do: [ :behavior |
		(Behavior methodDictionaryOf: behavior) keysAndValuesDo: [ :selector :method |
			((Behavior isMeta: behavior) and: [ selector == #initializeDeclaredBindings ]) ifFalse: [
				method sourceCode isNil ifTrue: [ ^ false ] ] ] ].
	^ true
]

{ #category : #classifying }
PackageManager class >> sourcesOf: aClass [
	"{ side. selector. source. category } of every method of the class and its metaclass, the
	instance side first, the selectors by name, the generated initializeDeclaredBindings left out
	(classDefine generates a new version's own, ADR-021's notes of slice A11.1)."
	| entries |
	entries := OrderedCollection new.
	(Array with: aClass with: (Behavior classOf: aClass)) do: [ :behavior | | methods |
		methods := Behavior methodDictionaryOf: behavior.
		(methods keys asArray sorted: [ :a :b | a asString <= b asString ]) do: [ :selector |
			((Behavior isMeta: behavior) and: [ selector == #initializeDeclaredBindings ]) ifFalse: [
				| method |
				method := methods at: selector.
				entries add: (Array
					with: ((Behavior isMeta: behavior) ifTrue: [ #class ] ifFalse: [ #instance ])
					with: selector
					with: method sourceCode
					with: method category) ] ] ].
	^ entries asArray
]

{ #category : #initialization }
PackageManager >> initialize [
	"The init turn (ADR-017 E.1): an empty registry filled with the packages the image was built
	from, nothing applied, no class versioned, no selector index and no retired index yet (the
	first query builds each)."
	packages := Dictionary new.
	applied := 0.
	versions := IdentityDictionary new.
	indexBuilds := 0.
	retiredBuilds := 0.
	retiredReads := 0.
	journalSequence := 0.
	self bootPackageRecords do: [ :each | packages at: each name put: each ]
]

{ #category : #private }
PackageManager >> bootPackageRecords [
	"The packages the image was built from (ADR-021 C.1): the Package values the image builder
	lowered from the manifests (WS-B7.1), Smalltalk packages, in load order."
	^ Smalltalk packages
]

{ #category : #'actor behaviour' }
PackageManager >> acceptsActorMessage: aSelector [
	"As my service's behaviour, a turn of my protocol alone (serviceProtocol; slice WS-MV6)."
	^ self class serviceProtocol includes: aSelector
]

{ #category : #'plain data' }
PackageManager >> isPlainName: anObject [
	"Whether anObject is a Symbol or a String, told by its class without a message to it (slice WS-MV6): what my queries take."
	^ anObject ~~ nil and: [ SystemChange isPlainName: anObject ]
]

{ #category : #applying }
PackageManager >> apply: aCodeChange [
	"A turn of the service: apply aCodeChange for no workspace, with no files to follow, not a tool's request (apply:origin:filesFollow:throughTools:)."
	^ self apply: aCodeChange origin: nil filesFollow: false throughTools: false
]

{ #category : #applying }
PackageManager >> apply: aCodeChange origin: anOriginOrNil filesFollow: aBoolean throughTools: aToolBoolean [
	"A turn of the service: apply aCodeChange and answer a CodeChangeResult, or a
	CodeChangeRefusal when nothing changed — a CompilationError, or a CompileError such as a class
	header's ParseError, is compileFailed, a KeyNotFound notFound, any other Error
	(ProtectedSemanticsError, BoundaryViolation, InvalidDeclaration, InvalidArgument, ...) refused
	with its class as the reason. Each primitive is atomic and every validation comes before the
	first, so a refusal leaves the image as it was. The change is applied with ChangeJournal origin
	bound to anOriginOrNil and ChangeJournal isThroughTools to aToolBoolean (a tool's request), and
	a change that changed something — not a refusal, not #noChange — is recorded through the
	journal's one seam in this turn (ADR-035 J.3, J.9; slice WS-MC1a): its request, the prior state
	of its target read before the apply (only while a recorder is installed), a sequence number of
	mine, which the answered result carries, the epoch after it, the workspace handle and whether a
	files entry follows."
	^ self apply: aCodeChange origin: anOriginOrNil writer: nil filesFollow: aBoolean throughTools: aToolBoolean expecting: nil
]

{ #category : #applying }
PackageManager >> apply: aCodeChange origin: anOriginOrNil writer: aWriterOrNil filesFollow: aBoolean throughTools: aToolBoolean expecting: aPriorStateTextOrNil [
	"apply:origin:filesFollow:throughTools:, the seam's turn, with the change's writer and the prior state a replay expects (slice WS-RJ1; ADR-035 J.3, J.4 item 4). The journal's entry names aWriterOrNil — or, without one, the workspace a tool's request came for, else 'tools', and for a change no tool asked for (an evaluation's own apply:) 'evaluation', with its workspace. With aPriorStateTextOrNil the target's state now — priorStateOf:, as ChangeJournal textOfState: writes it — is compared with it before anything is applied, and another state refuses the change as stale, naming both, so that a replay never overwrites a target that changed since its entry was made. Since WS-MV2's review (m5) and WS-MV3's, a write's base is compared here too, in one check: an expectation list's entry for the change's target (expectationOf:in:) — its state, and for a class its comment —, so that a change landing between a base's check and this turn is refused."
	"Since slice WS-MV6 the request is plain data of my own classes alone, as the class side
	checked it in the caller's process: a request sent another way is refused here."
	((self class isPlainChange: aCodeChange) and: [ (SystemChange isPlainName: anOriginOrNil) and: [ (SystemChange isPlainName: aWriterOrNil) and: [ (aBoolean == true or: [ aBoolean == false ]) and: [ (aToolBoolean == true or: [ aToolBoolean == false ]) and: [ self class isPlainExpectation: aPriorStateTextOrNil ] ] ] ] ])
		ifFalse: [ ^ CodeChangeRefusal tag: #refused text: 'PackageManager takes a change of its own classes and plain data alone' ].
	ChangeJournal isSentByWorkspaceEvaluation ifTrue: [
		^ (aWriterOrNil isNil and: [ aBoolean not and: [ aToolBoolean not and: [ aPriorStateTextOrNil isNil ] ] ])
			ifTrue: [ self applyForEvaluation: aCodeChange ]
			ifFalse: [ self refusedEvaluation: self class toolsFormInEvaluationText ] ].
	^ self applyPlain: aCodeChange origin: anOriginOrNil writer: aWriterOrNil filesFollow: aBoolean throughTools: aToolBoolean expecting: aPriorStateTextOrNil
]

{ #category : #applying }
PackageManager >> applyForEvaluation: aCodeChange [
	"aCodeChange for an evaluation or a test run of an MCP workspace, which sent the running turn's message (ChangeJournal isSentByWorkspaceEvaluation): whichever way it reached me, through my class side, its request: or my reference. It is signed with the sender's own writer and workspace, whatever the message says, and refused, before any effect, where it would replace another writer's code (conflictOfEvaluation:) or take values from objects (withoutLosses:): an evaluation can ask nobody."
	| origin writer conflict result |
	origin := ChangeJournal originOfSender.
	writer := ChangeJournal writerOfSender.
	conflict := ChangeJournal origin: origin writer: writer throughTools: false during: [ self class conflictOfEvaluation: aCodeChange ].
	conflict isNil ifFalse: [ ^ self refusedEvaluation: conflict ].
	result := self applyPlain: (self class withoutLosses: aCodeChange) origin: origin writer: writer filesFollow: false throughTools: false expecting: nil.
	^ (self class lossesOfEvaluation: result) ifNil: [ result ] ifNotNil: [ :text | self refusedEvaluation: text ]
]

{ #category : #applying }
PackageManager >> refusedEvaluation: aString [
	"The refusal of what an evaluation of a workspace may not do, which my class side signals there as CodeChangeConflict."
	^ CodeChangeRefusal tag: #refused text: aString reason: #CodeChangeConflict properties: nil
]

{ #category : #applying }
PackageManager >> applyPlain: aCodeChange origin: anOriginOrNil writer: aWriterOrNil filesFollow: aBoolean throughTools: aToolBoolean expecting: aPriorStateTextOrNil [
	"The same of a change that is plain data and whose sender may make it."
	| expected prior writer result |
	Checkpoint reach: #packageManagerApplying.
	expected := self expectationOf: aCodeChange in: aPriorStateTextOrNil.
	prior := (ChangeJournal isRecording or: [ expected notNil ]) ifTrue: [ self priorStateOf: aCodeChange ] ifFalse: [ nil ].
	expected isNil ifFalse: [ | now |
		now := ChangeJournal textOfState: prior.
		(self expectation: expected metBy: now for: aCodeChange) ifFalse: [
			^ CodeChangeRefusal tag: #stale text: (self staleTextOf: aCodeChange expected: expected now: now) ] ].
	(self staleMethodOf: aCodeChange in: aPriorStateTextOrNil) ifNotNil: [ :text | ^ CodeChangeRefusal tag: #stale text: text ].
	writer := aWriterOrNil ifNil: [ self writerOfChangeFor: anOriginOrNil throughTools: aToolBoolean ].
	result := ChangeJournal origin: anOriginOrNil writer: writer throughTools: aToolBoolean during: [
		[ aCodeChange applyIn: self ]
			on: CompilationError, CompileError do: [ :e | e return: (CodeChangeRefusal tag: #compileFailed text: e messageText asString) ]
			on: Error do: [ :e | e return: (self refusalFor: e concerning: nil) ] ].
	(result isRefusal or: [ result kind == #noChange ]) ifTrue: [ ^ result ].
	journalSequence := journalSequence + 1.
	ChangeJournal record: (ChangeJournalEntry
		change: aCodeChange
		prior: prior
		sequence: journalSequence
		epoch: result epoch
		workspace: anOriginOrNil
		writer: writer
		filesFollow: aBoolean).
	^ result withSequence: journalSequence
]

{ #category : #journal }
PackageManager >> writerOfChangeFor: anOriginOrNil throughTools: aBoolean [
	"Whose a change is that names no writer: a tool's the workspace's; any other its sender's (ChangeJournal writerOfSender), so that what an evaluation in a browser's tab saves is its user's, whom Claude asks before it replaces it."
	aBoolean ifFalse: [ ChangeJournal writerOfSender ifNotNil: [ :writer | ^ writer ] ].
	^ ChangeJournal writerFor: anOriginOrNil throughTools: aBoolean
]

{ #category : #journal }
PackageManager >> priorStateOf: aCodeChange [
	"The state of aCodeChange's target before the apply, as the change journal records it (ADR-035 J.3: the method's source or absent, the class definition, the package record; WS-RJ1 hashes it): for a method save or removal the source of the method the side defines under the selector — read from the save's source with the in-image Parser — or #absent; for a class change the class bound to the name described by its definition's deciding parts (priorStateOfClass:) or #absent; for a package change { #package. name. requires. comment } or #absent (priorStateOfPackage:; the comment since the review of slice WS-K42, n1). A value: Symbols, Strings, Integers, nil and read-only Arrays of them."
	| kind |
	kind := aCodeChange kind.
	(kind == #methodSave or: [ kind == #methodRemoval ]) ifTrue: [
		| behavior selector method |
		behavior := self behaviorNamed: aCodeChange className side: aCodeChange side.
		behavior == nil ifTrue: [ ^ #absent ].
		selector := kind == #methodRemoval
			ifTrue: [ aCodeChange selector ]
			ifFalse: [ [ (Parser parseMethod: aCodeChange source) selector ] on: Error do: [ :error | error return: nil ] ].
		selector isNil ifTrue: [ ^ #absent ].
		method := Behavior methodOf: behavior at: selector asSymbol.
		^ method isNil ifTrue: [ #absent ] ifFalse: [ (method sourceCode ifNil: [ #noSource ]) ] ].
	kind == #classSave ifTrue: [
		| name |
		name := [ (ClassDefinitionReader read: aCodeChange definition) name ] on: Error do: [ :error | error return: nil ].
		^ self priorStateOfClass: (self boundClassNamed: name) ].
	(kind == #classUpdate or: [ kind == #classRemoval ]) ifTrue: [
		^ self priorStateOfClass: (self boundClassNamed: aCodeChange className) ].
	(kind == #packageDefinition or: [ kind == #packageRemoval ]) ifTrue: [
		^ (packages at: aCodeChange name ifAbsent: [ nil ])
			ifNil: [ #absent ]
			ifNotNil: [ :record | self priorStateOfPackage: record ] ].
	^ #absent
]

{ #category : #journal }
PackageManager >> expectationOf: aCodeChange in: anExpectationOrNil [
	"What aCodeChange expects of its target: a replay's one text for every change, or from an expectation list (PackageManager class >> isExpectationList:) the entry under aCodeChange's target (keyOfChange:), nil for none (the review of slice WS-MV3; WS-MV2's class base is such an entry)."
	| key |
	(anExpectationOrNil isNil or: [ anExpectationOrNil isKindOf: String ]) ifTrue: [ ^ anExpectationOrNil ].
	key := self keyOfChange: aCodeChange.
	key isNil ifTrue: [ ^ nil ].
	^ anExpectationOrNil detect: [ :each | (each at: 1) = key ] ifNone: [ nil ]
]

{ #category : #journal }
PackageManager >> staleMethodOf: aCodeChange in: anExpectationOrNil [
	"Which method that comes with aCodeChange, a class definition or a header change, is no longer as an
	expectation list has it, as the refusal's text, or nil: a method that another writer saved after
	its base was checked is never replaced unseen."
	(anExpectationOrNil isNil or: [ (anExpectationOrNil isKindOf: String) or: [ (#(#classSave #classUpdate) includes: aCodeChange kind) not ] ]) ifTrue: [ ^ nil ].
	anExpectationOrNil do: [ :entry |
		(((entry at: 1) beginsWith: 'method ') and: [ (ChangeJournal state: (self stateTextOf: (entry at: 1)) matches: (entry at: 2)) not ]) ifTrue: [
			^ 'the ', (entry at: 1), ' changed after its base was checked: read it again' ] ].
	^ nil
]

{ #category : #journal }
PackageManager >> expectation: anExpectation metBy: aStateText for: aCodeChange [
	"Whether the target's state now, aStateText, is what anExpectation (expectationOf:in:) expects: a replay's text, or an entry's state — and for a class's entry its comment too, compared in this turn (slice WS-MV2's review, m5)."
	(anExpectation isKindOf: String) ifTrue: [ ^ ChangeJournal state: aStateText matches: anExpectation ].
	(ChangeJournal state: aStateText matches: (anExpectation at: 2)) ifFalse: [ ^ false ].
	anExpectation size < 3 ifTrue: [ ^ true ].
	^ (self commentOfTargetOf: aCodeChange) = (anExpectation at: 3)
]

{ #category : #journal }
PackageManager >> staleTextOf: aCodeChange expected: anExpectation now: aStateText [
	"The text of the refusal of a change whose target is not as anExpectation expects, a replay's text
	or an expectation list's entry: it names the target, the class, the method or the package."
	| target states |
	target := 'the ', ((self keyOfChange: aCodeChange) ifNil: [ 'target of ', aCodeChange printString ]).
	states := self briefStates: ((anExpectation isKindOf: String) ifTrue: [ anExpectation ] ifFalse: [ anExpectation at: 2 ]) and: aStateText.
	(anExpectation isKindOf: String) ifTrue: [
		^ target, ' is not as the change journal''s entry found it — then: ', (states at: 1), '; now: ', (states at: 2), '. Replay the entries before this one that change it first, or make the change on what is there now' ].
	anExpectation size > 2 ifTrue: [
		^ target, ' changed since the base its save names: its header or its comment — then: ', (states at: 1), '; now: ', (states at: 2) ].
	^ target, ' changed after its base was checked — then: ', (states at: 1), '; now: ', (states at: 2)
]

{ #category : #journal }
PackageManager >> expectationOf: aTargetKey [
	"A request (the class side's): an expectation list's entry for the target, its state and, for a class, its comment, read in this one turn (a package's comment is part of its state, priorStateOfPackage:)."
	| state parts class |
	(self isPlainName: aTargetKey) ifFalse: [ ^ { 'absent'. 'absent' } asReadOnlyCopy ].
	state := self stateTextOf: aTargetKey.
	parts := aTargetKey substrings: ' '.
	class := (parts size = 2 and: [ parts first = 'class' ]) ifTrue: [ self boundClassNamed: (parts at: 2) ] ifFalse: [ nil ].
	class == nil ifTrue: [ ^ { aTargetKey. state } asReadOnlyCopy ].
	^ { aTargetKey. state. (Behavior commentOf: class) ifNil: [ '' ] } asReadOnlyCopy
]

{ #category : #journal }
PackageManager >> keyOfChange: aCodeChange [
	"The key of aCodeChange's target as the MCP endpoint's record of latest writers writes it — 'method <class> <side> <selector>', 'class <name>', 'package <name>' —, or nil."
	| kind |
	kind := aCodeChange kind.
	(kind == #methodSave or: [ kind == #methodRemoval ]) ifTrue: [ | selector |
		selector := kind == #methodRemoval
			ifTrue: [ aCodeChange selector ]
			ifFalse: [ [ (Parser parseMethod: aCodeChange source) selector ] on: Error do: [ :error | error return: nil ] ].
		selector isNil ifTrue: [ ^ nil ].
		^ 'method ', aCodeChange className asString, ' ', aCodeChange side asString, ' ', selector asString ].
	kind == #classSave ifTrue: [
		^ ([ (ClassDefinitionReader read: aCodeChange definition) name ] on: Error do: [ :error | error return: nil ])
			ifNotNil: [ :name | 'class ', name asString ] ].
	(kind == #classUpdate or: [ kind == #classRemoval ]) ifTrue: [ ^ 'class ', aCodeChange className asString ].
	(kind == #packageDefinition or: [ kind == #packageRemoval ]) ifTrue: [ ^ 'package ', aCodeChange name asString ].
	^ nil
]

{ #category : #journal }
PackageManager >> stateTextOf: aTargetKey [
	"A request (the class side's): the target's state as priorStateOf: reads it for a change of it."
	| parts kind |
	(self isPlainName: aTargetKey) ifFalse: [ ^ 'absent' ].
	parts := aTargetKey substrings: ' '.
	parts isEmpty ifTrue: [ ^ 'absent' ].
	kind := parts first.
	(kind = 'method' and: [ parts size = 4 ]) ifTrue: [ | behavior method |
		behavior := self behaviorNamed: (parts at: 2) side: (parts at: 3) asSymbol.
		behavior == nil ifTrue: [ ^ 'absent' ].
		method := Behavior methodOf: behavior at: (parts at: 4) asSymbol.
		^ ChangeJournal textOfState: (method isNil ifTrue: [ #absent ] ifFalse: [ method sourceCode ifNil: [ #noSource ] ]) ].
	(kind = 'class' and: [ parts size = 2 ]) ifTrue: [ ^ ChangeJournal textOfState: (self priorStateOfClass: (self boundClassNamed: (parts at: 2))) ].
	(kind = 'package' and: [ parts size = 2 ]) ifTrue: [
		^ ChangeJournal textOfState: ((packages at: (parts at: 2) asSymbol ifAbsent: [ nil ])
			ifNil: [ #absent ]
			ifNotNil: [ :record | self priorStateOfPackage: record ]) ].
	^ 'absent'
]

{ #category : #journal }
PackageManager >> briefStates: aStateText and: anotherText [
	"Two states for a refusal, the first lines, or where these look the same, the first place at which the two differ: 'line 3: …'."
	| first second var line var start var index |
	first := self briefState: aStateText.
	second := self briefState: anotherText.
	(first = second and: [ aStateText ~= anotherText ]) ifFalse: [ ^ { first. second } ].
	line := 1.
	start := 1.
	index := 1.
	[ index <= aStateText size and: [ index <= anotherText size and: [ (aStateText at: index) = (anotherText at: index) ] ] ] whileTrue: [
		(aStateText at: index) = Character lf ifTrue: [ line := line + 1. start := index + 1 ].
		index := index + 1 ].
	start := start max: index - 60.
	^ { aStateText. anotherText } collect: [ :each |
		'line ', line printString, ': ', (start > each size ifTrue: [ 'nothing more' ] ifFalse: [ self briefState: (each copyFrom: start to: each size) ]) ]
]

{ #category : #journal }
PackageManager >> briefState: aStateText [
	"A prior state's text for a refusal: its first line, cut at 120 characters."
	| head var end |
	head := aStateText copyFrom: 1 to: (aStateText size min: 121).
	end := head indexOf: Character lf.
	end = 0 ifTrue: [ end := head indexOf: Character cr ].
	end > 0 ifTrue: [ ^ head copyFrom: 1 to: end - 1 ].
	head size <= 120 ifTrue: [ ^ head ].
	^ (head copyFrom: 1 to: 120), '…'
]

{ #category : #journal }
PackageManager >> classStateOf: aName [
	"A request (the class side's); 'absent' for a name that is no text (slice WS-MV6)."
	(self isPlainName: aName) ifFalse: [ ^ ChangeJournal textOfState: #absent ].
	^ ChangeJournal textOfState: (self priorStateOfClass: (self boundClassNamed: aName))
]

{ #category : #journal }
PackageManager >> commentOfTargetOf: aCodeChange [
	"The comment of the class a class change targets — the class bound to its name, the header's for a ClassSave —, '' for none, nil when no class is bound to it (slice WS-MV2: a class pane's base)."
	| name class |
	name := aCodeChange kind == #classSave
		ifTrue: [ [ (ClassDefinitionReader read: aCodeChange definition) name ] on: Error do: [ :error | error return: nil ] ]
		ifFalse: [ [ aCodeChange className ] on: Error do: [ :error | error return: nil ] ].
	class := self boundClassNamed: name.
	class == nil ifTrue: [ ^ nil ].
	^ (Behavior commentOf: class) ifNil: [ '' ]
]

{ #category : #journal }
PackageManager >> priorStateOfPackage: aPackage [
	"A package record's state, for the journal and an expectation (priorStateOf:, stateTextOf:): { #package. name. requires. comment } — its requirements and, since the review of slice WS-K42 (n1), its comment, which a redefinition changes, so that a replayed redefinition is refused where either changed since its entry was made."
	^ { #package. aPackage name. aPackage requires asArray. aPackage comment } asReadOnlyCopy
]

{ #category : #journal }
PackageManager >> priorStateOfClass: aClassOrNil [
	"A class's state before a change, for the journal (priorStateOf:): #absent for nil, otherwise { #class. name. version. kind. superclass name. package. category. instance variables. class variables } — the parts that decide what the class is, which WS-RJ1 hashes as the definition's state."
	aClassOrNil == nil ifTrue: [ ^ #absent ].
	^ {
		#class.
		(Behavior nameOf: aClassOrNil) asSymbol.
		self versionOf: aClassOrNil.
		self class kindOf: aClassOrNil.
		self class superclassNameOf: aClassOrNil.
		(Behavior packageOf: aClassOrNil).
		self class categoryOf: aClassOrNil.
		(self class instanceVariablesOf: aClassOrNil) asArray asReadOnlyCopy.
		((Behavior classVariableNamesOf: aClassOrNil) collect: [ :each | each asSymbol ]) asArray asReadOnlyCopy } asReadOnlyCopy
]

{ #category : #applying }
PackageManager >> applyMethodSave: aMethodSave [
	"ADR-021 C.2's sequence: the category (categoryRefusalFor:in:), compile, the staleness check, install (the protected selectors
	refused by the primitive), the notification (addSelector:withMethod:'s), the selector index
	(one name entered: the install advances the epoch once), the reply."
	| behavior method selector kind before epoch |
	behavior := self behaviorNamed: aMethodSave className side: aMethodSave side.
	behavior == nil ifTrue: [ ^ self noClassNamed: aMethodSave className ].
	(self categoryRefusalFor: aMethodSave in: (Behavior packageOf: behavior)) ifNotNil: [ :refusal | ^ refusal ].
	method := Compiler compile: aMethodSave source in: behavior classified: (self categorySymbolOf: aMethodSave category).
	Checkpoint reach: #packageManagerCompiled.
	selector := method selector.
	(self staleRefusalFor: aMethodSave selector: selector) ifNotNil: [ :refusal | ^ refusal ].
	kind := (Behavior includesSelector: selector in: behavior) ifTrue: [ #methodChanged ] ifFalse: [ #methodAdded ].
	before := RuntimeDiagnostics codeModificationEpoch.
	[ Behavior in: behavior addSelector: selector withMethod: method ]
		on: Error
		do: [ :e | ^ self refusalFor: e concerning: selector ].
	epoch := RuntimeDiagnostics codeModificationEpoch.
	self
		index: [ self enter: aMethodSave className under: selector in: (self indexOfSide: aMethodSave side); star: aMethodSave className category: method category ]
		retiring: nil
		afterAdvancing: 1
		from: before.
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
	"ADR-021 C.2: removeSelector: removes the method and publishes #methodRemoved, and the
	selector index loses the name (the removal advances the epoch once); a selector the side does
	not define is notFound."
	| behavior before epoch |
	behavior := self behaviorNamed: aMethodRemoval className side: aMethodRemoval side.
	behavior == nil ifTrue: [ ^ self noClassNamed: aMethodRemoval className ].
	(Behavior includesSelector: aMethodRemoval selector in: behavior)
		ifFalse: [ ^ CodeChangeRefusal tag: #notFound text: (Behavior nameOf: behavior), ' does not define ', aMethodRemoval selector printString ].
	before := RuntimeDiagnostics codeModificationEpoch.
	[ Behavior in: behavior removeSelector: aMethodRemoval selector ]
		on: Error
		do: [ :e | ^ self refusalFor: e concerning: aMethodRemoval selector ].
	epoch := RuntimeDiagnostics codeModificationEpoch.
	self
		index: [ self withdraw: aMethodRemoval className under: aMethodRemoval selector in: (self indexOfSide: aMethodRemoval side) ]
		retiring: nil
		afterAdvancing: 1
		from: before.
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
	"ADR-021 C.6: the definition joins the registry as a Package record — its policies #immutable,
	code written in the image being ADR-012's and ADR-014's — and #packageDefined is published; a
	name already defined or a requirement the registry does not know is refused. A redefinition
	is applyPackageRedefinition:'s (slice WS-K42). A program that defines its package at each start
	finds it there once a class was saved into it, and the same definition again is no change and no
	refusal for it. A name that takes methods from another package (methodsTakenBy:) is refused where
	the page or Claude defines it, who can be asked first; a program is not stopped by it, and the
	result's warning says it."
	| name taken |
	aPackageDefinition redefines ifTrue: [ ^ self applyPackageRedefinition: aPackageDefinition ].
	name := aPackageDefinition name.
	(packages includesKey: name) ifTrue: [
		(ChangeJournal isThroughTools not and: [ self isDefined: name as: aPackageDefinition ]) ifTrue: [
			^ CodeChangeResult kind: #noChange named: name epoch: RuntimeDiagnostics codeModificationEpoch ].
		^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' is already defined' ].
	(Package isFolderName: name asString) ifFalse: [
		^ self refused: 'a package can not be called `', name asString, '`: its folder has its name, and the tools write folders whose names have ', Package wordsOfFolderNames properties: #(#name) ].
	aPackageDefinition requires do: [ :each |
		(packages includesKey: each)
			ifFalse: [ ^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' requires the unknown package ', each printString ] ].
	taken := self methodsTakenBy: name.
	(taken notEmpty and: [ ChangeJournal isThroughTools ]) ifTrue: [ ^ self refusalOf: name taking: taken ].
	(ChangeJournal isThroughTools ifTrue: [ self inCapitals: name among: packages keys ] ifFalse: [ nil ]) ifNotNil: [ :other |
		^ self refused: 'a package can not be called `', name asString, '`: on a Mac and on Windows, where capitals in the names of files don''t count, its folder would be that of ', other asString, '. Give it another name' properties: #(#name) ].
	names := nil.
	packages at: name put: (Package
		name: name
		requires: aPackageDefinition requires
		temporaries: aPackageDefinition temporaries
		classVariables: aPackageDefinition classVariables
		comment: aPackageDefinition comment).
	applied := applied + 1.
	^ self publish: #packageDefined for: name warnings: (taken isEmpty ifTrue: [ #() ] ifFalse: [ { self wordsOf: name taking: taken } ])
]

{ #category : #private }
PackageManager >> isDefined: aClass as: aDefinition by: aClassSave [
	"Whether aClass is what aClassSave, whose header is aDefinition, would define: the same header in the same package, and its methods there with the same text and category. aClass may have more. White space between two words doesn't count: a file has a method's body on lines of its own."
	(Behavior packageOf: aClass) == aClassSave package ifFalse: [ ^ false ].
	(self classificationOf: aDefinition package: aClassSave package comment: aClassSave comment against: aClass) isNoChange ifFalse: [ ^ false ].
	^ (self methodsOfSave: aClassSave) allSatisfy: [ :triple | | selector method |
		selector := [ (Parser parseMethod: (triple at: 2)) selector ] on: Error do: [ :error | error return: nil ].
		method := selector isNil ifTrue: [ nil ] ifFalse: [
			Behavior methodOf: ((triple at: 1) == #class ifTrue: [ Behavior classOf: aClass ] ifFalse: [ aClass ]) at: selector ].
		method notNil and: [ method category asString = (triple at: 3) asString and: [ (self wordsOfSource: method sourceCode) = (self wordsOfSource: (triple at: 2)) ] ] ]
]

{ #category : #private }
PackageManager >> wordsOfSource: aString [
	"The texts of a method's tokens, and behind them those of its comments: a file has a comment of the pattern behind it."
	| scanner words |
	scanner := Scanner on: aString asString.
	words := OrderedCollection new.
	[ #(#eof #error) includes: scanner next ] whileFalse: [ words add: (scanner textFrom: scanner tokenStart to: scanner tokenEnd) ].
	scanner tokenKind == #error ifTrue: [ ^ { aString asString } ].
	scanner comments do: [ :each | words add: (scanner textFrom: each key to: each value) ].
	^ words asArray
]

{ #category : #private }
PackageManager >> inCapitals: aName among: someNames [
	"The one of someNames that differs from aName in capitals alone, or nil."
	^ someNames asArray detect: [ :each | each ~~ aName and: [ each asString sameAs: aName asString ] ] ifNone: [ nil ]
]

{ #category : #private }
PackageManager >> isDefined: aName as: aPackageDefinition [
	"Whether the record of the package aName says what aPackageDefinition does: an empty comment is none, as its package.st has it."
	| record text |
	record := packages at: aName.
	text := [ :comment | comment isNil ifTrue: [ '' ] ifFalse: [ comment asString ] ].
	^ record requires asArray = aPackageDefinition requires asArray and: [ (text value: record comment) = (text value: aPackageDefinition comment) ]
]

{ #category : #applying }
PackageManager >> applyPackageRedefinition: aPackageDefinition [
	"Slice WS-K42 (ADR-035 K.4 item 3: define_package of an existing package): the record of the
	package the registry holds is replaced by one of the definition's requirements and comment and
	the record's own policies — a package of the image may be #classic, and its code was compiled
	so —, and #packageChanged is published; a record that would stay as it is answers #noChange,
	publishing nothing. notFound for a package the registry does not hold; refused, before
	effect, for a requirement the registry does not hold or one that would make the package
	require itself, the cycle named."
	| name record cycle |
	name := aPackageDefinition name.
	record := packages at: name ifAbsent: [ ^ CodeChangeRefusal tag: #notFound text: 'no package named ', name printString, ': a redefinition changes a package the registry holds (define it first)' ].
	aPackageDefinition requires do: [ :each |
		(packages includesKey: each)
			ifFalse: [ ^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' would require the unknown package ', each printString ] ].
	cycle := self requirementCycleOf: name through: aPackageDefinition requires.
	cycle isNil ifFalse: [
		^ CodeChangeRefusal tag: #refused text: 'the package ', name printString, ' would require itself: ', (self textOfRequirementPath: cycle), ' (#requires is the load order, which a cycle cannot have)' ].
	(record requires asArray = aPackageDefinition requires asArray and: [ record comment = aPackageDefinition comment ])
		ifTrue: [ ^ CodeChangeResult kind: #noChange named: name epoch: RuntimeDiagnostics codeModificationEpoch ].
	packages at: name put: (Package
		name: name
		requires: aPackageDefinition requires
		temporaries: record temporaries
		classVariables: record classVariables
		comment: aPackageDefinition comment).
	applied := applied + 1.
	^ self publish: #packageChanged for: name
]

{ #category : #applying }
PackageManager >> requirementCycleOf: aName through: someNames [
	"The cycle the requirements someNames would give the package aName — the names from aName
	through its requirements back to aName, a read-only Array of Symbols, { aName. aName } when it
	would require itself — or nil: whether aName can be reached from someNames along the
	registry's requirements (slice WS-K42)."
	| seen |
	seen := Set new.
	someNames do: [ :each |
		(self requirementPathFrom: each to: aName seen: seen) ifNotNil: [ :path | ^ ({ aName }, path) asReadOnlyCopy ] ].
	^ nil
]

{ #category : #applying }
PackageManager >> requirementPathFrom: aName to: aTarget seen: aSet [
	"The names from aName along the registry's requirements to aTarget, an Array, or nil; aSet the
	names already walked, so that every package is walked once."
	aName == aTarget ifTrue: [ ^ { aTarget } ].
	(aSet includes: aName) ifTrue: [ ^ nil ].
	aSet add: aName.
	((packages at: aName ifAbsent: [ nil ]) ifNil: [ #() ] ifNotNil: [ :record | record requires ]) do: [ :each |
		(self requirementPathFrom: each to: aTarget seen: aSet) ifNotNil: [ :path | ^ { aName }, path ] ].
	^ nil
]

{ #category : #applying }
PackageManager >> textOfRequirementPath: somePackageNames [
	"A requirement path in words: Shapes requires Geometry, which requires Shapes."
	| text |
	text := StringBuilder new.
	somePackageNames doWithIndex: [ :each :index |
		index = 1 ifFalse: [ text nextPutAll: (index = 2 ifTrue: [ ' requires ' ] ifFalse: [ ', which requires ' ]) ].
		text nextPutAll: each asString ].
	^ text contents
]

{ #category : #applying }
PackageManager >> applyPackageRemoval: aPackageRemoval [
	"ADR-021 C.6: a package with classes bound to their names in the image, one another package
	requires, or one with methods on other packages' classes (refusalOfLeavingMethods:), is refused; an unknown one is notFound; otherwise the record leaves the registry and
	#packageRemoved is published. A retired or removed class of the package does not keep it."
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
	(self refusalOfLeavingMethods: name) ifNotNil: [ :refusal | ^ refusal ].
	packages removeKey: name.
	names := nil.
	applied := applied + 1.
	^ self publish: #packageRemoved for: name
]

{ #category : #applying }
PackageManager >> applyClassSave: aClassSave [
	"ADR-021 C.3, C.5: the header read (a ParseError is compileFailed), the package checked — one
	of my registry's, not the kernel's, the header's own #package agreeing —, then a new class, or
	with newVersion a new version of the class bound to the header's name."
	| definition headerPackage |
	definition := ClassDefinitionReader read: aClassSave definition.
	definition isExtension ifTrue: [ ^ CodeChangeRefusal tag: #refused text: 'an Extension header defines no class: a class definition is a Class { ... } header' ].
	(packages includesKey: aClassSave package)
		ifFalse: [ ^ CodeChangeRefusal tag: #notFound text: 'no package named ', aClassSave package printString, ': a class is created into a package the image has (define it first, PackageDefinition)' ].
	(self class isKernelPackage: aClassSave package)
		ifTrue: [ ^ self refused: 'the package ', aClassSave package printString, ' is the kernel''s: ManyTalk takes no class of yours into Kernel-*, System or SUnit; choose a package of your own' properties: #(#package) ].
	headerPackage := definition extraAt: #package.
	(headerPackage isNil or: [ headerPackage asSymbol == aClassSave package ])
		ifFalse: [ ^ self refused: 'the header''s #package ', headerPackage asSymbol printString, ' is not the package ', aClassSave package printString, ' the class is defined into' properties: #(#package) ].
	aClassSave methods do: [ :each |
		(each size = 3 or: [ (each at: 4) == definition name asSymbol ]) ifFalse: [
			^ self refused: 'a method of ', (each at: 4) asString, ' comes with the definition of ', definition name asString, ', whose own methods alone do: save any other by itself (save_method)' properties: #(#methods) ] ].
	(self categoryRefusalOfMethods: aClassSave methods forClassNamed: definition name in: aClassSave package) ifNotNil: [ :refusal | ^ refusal ].
	^ aClassSave newVersion
		ifTrue: [ self applyNewVersion: aClassSave definition: definition ]
		ifFalse: [ self applyNewClass: aClassSave definition: definition ]
]

{ #category : #applying }
PackageManager >> applyClassUpdate: aClassUpdate [
	"ADR-021 C.4: classify first — #noChange answers without a change record, #ordinary is applied
	in place through Class >> privateUpdate: and published as #classChanged, #layoutChanging with the
	objects that exist (reshape:by:to:), and a descriptor-changing or refused header is answered as
	refused with the classification and nothing changes. The update advances the epoch once and may
	regenerate the class side's initializeDeclaredBindings (a class variable added with a form), so the
	selector index enters the class's own selectors again."
	| class definition epoch classification others update |
	class := self boundClassNamed: aClassUpdate className.
	class == nil ifTrue: [ ^ self noClassNamed: aClassUpdate className ].
	definition := ClassDefinitionReader read: aClassUpdate definition.
	definition isExtension ifTrue: [ ^ CodeChangeRefusal tag: #refused text: 'an Extension header changes no class header: a ClassUpdate takes a Class { ... } header' ].
	(self categoryRefusalOfMethods: aClassUpdate methods forClassNamed: definition name in: (Behavior packageOf: class)) ifNotNil: [ :refusal | ^ refusal ].
	"Read before the class's variables are: a layout that changes after this refuses the change, which is made up again."
	epoch := RuntimeDiagnostics layoutEpoch.
	classification := self classificationOf: definition package: nil comment: aClassUpdate comment renamed: aClassUpdate renamed against: class.
	classification isLayoutChanging ifTrue: [
		^ (self reshape: class by: aClassUpdate to: definition from: epoch) ifNil: [ self applyClassUpdate: aClassUpdate ] ].
	(aClassUpdate methods notEmpty and: [ classification isNoChange or: [ classification isOrdinary ] ]) ifTrue: [
		^ self refused: 'methods come with a new class, a new version or new instance variables: this header brings none of ', (Behavior nameOf: class) asString, ', so save the methods one by one (save_method)' properties: #(#methods) ].
	classification isNoChange ifTrue: [
		^ CodeChangeResult kind: #noChange className: (Behavior nameOf: class) asSymbol classKind: (self class kindOf: class) version: (self versionOf: class) package: (Behavior packageOf: class) epoch: RuntimeDiagnostics codeModificationEpoch ].
	classification isOrdinary ifFalse: [ ^ CodeChangeRefusal refusedBy: classification ].
	"Where a method means a class variable that is added by what it used so far, both change in one event."
	others := self methodsThatMean: definition in: class but: #().
	(others isKindOf: CodeChangeRefusal) ifTrue: [ ^ others ].
	others isEmpty ifFalse: [
		^ (self reshape: class by: aClassUpdate to: definition from: epoch) ifNil: [ self applyClassUpdate: aClassUpdate ] ].
	update := self updateOf: class to: definition comment: aClassUpdate comment.
	^ SystemChangeNotifier changing: 1 during: [ | before |
		before := RuntimeDiagnostics codeModificationEpoch.
		Behavior privateIn: class update: update.
		self index: [ self enterClass: class ] retiring: nil afterAdvancing: 1 from: before.
		applied := applied + 1.
		self publishChangeOf: class properties: (self propertiesOfUpdate: update) lists: #() since: before warnings: #() changes: nil methods: #() ]
]

{ #category : #applying }
PackageManager >> reshape: aClass by: aClassUpdate to: aDefinition from: aLayoutEpoch [
	"The change of aClass in place to aDefinition, with the methods that it concerns, in one event: other
	instance variables for aClass and for the objects of it, and of the classes below it, that exist
	(§28.3, D274), what else the header changes, class variables among it, and the methods that come
	along. Everything is compiled first, then one event (Behavior class >> privateReshape:) makes the
	whole change or none of it. A method of the class or of one below it that used a class variable or
	a global by the name of a new variable means the variable now, as it would if it were saved again:
	it is compiled anew in the same event, and the answer warns of it. One that used a variable which
	goes has to come along; one whose variable only gets another name gets it into its source, unless it
	comes along itself. Answers nil where another change of a layout or of the class's variables came
	between, for which the caller begins again."
	| var renamed package installed named others methods update change old users changes properties replaced |
	package := self packageOf: aDefinition explicit: nil for: aClass.
	installed := self methods: aClassUpdate methods for: aClass to: aDefinition package: package.
	(installed isKindOf: CodeChangeRefusal) ifTrue: [ ^ installed ].
	old := self class instanceVariablesOf: aClass.
	changes := old = aDefinition instanceVariables asArray
		ifTrue: [ nil ]
		ifFalse: [ VariableChanges of: (Behavior nameOf: aClass) from: old to: aDefinition instanceVariables asArray renamed: aClassUpdate renamed ].
	users := changes isNil ifTrue: [ #() ] ifFalse: [ self usersOf: changes in: aClass but: installed ].
	(users anySatisfy: [ :each | changes removed includes: (each at: 3) ]) ifTrue: [
		^ self
			refusalOf: aClassUpdate
			users: ((users select: [ :each | changes removed includes: (each at: 3) ]) collect: [ :each | self userFor: each why: nil ])
			for: aClass
			to: aDefinition
			from: aLayoutEpoch ].
	renamed := self renamedMethods: users by: changes in: aClass to: aDefinition.
	(renamed at: 2) isEmpty ifFalse: [
		^ self refusalOf: aClassUpdate users: (renamed at: 2) for: aClass to: aDefinition from: aLayoutEpoch ].
	renamed := renamed at: 1.
	installed addAll: renamed.
	others := self methodsThatMean: aDefinition in: aClass but: installed.
	(others isKindOf: CodeChangeRefusal) ifTrue: [ ^ others ].
	methods := installed asArray, (others collect: [ :each | each first ]) asArray.
	update := self updateOf: aClass to: aDefinition comment: aClassUpdate comment.
	change := OrderedCollection new.
	changes isNil ifFalse: [
		change add: #classes -> { { aClass. aDefinition instanceVariables asArray } }.
		change add: #renamed -> (self class renamedEntries: aClassUpdate renamed of: aClass).
		(aClassUpdate removed isNil or: [ changes removed isEmpty ]) ifFalse: [
			change add: #agreed -> ((changes removed collect: [ :name |
				(aClassUpdate removed detect: [ :pair | (pair at: 1) == name ] ifNone: [ { name. 0 } ]) at: 2 ]) asArray) ] ].
	change add: #layoutEpoch -> aLayoutEpoch.
	methods isEmpty ifFalse: [ change add: #methods -> methods ].
	update isEmpty ifFalse: [ change add: #update -> { { aClass. update } } ].
	properties := self ordered: (changes isNil ifTrue: [ #() ] ifFalse: [ #(#instanceVariables) ]), (self propertiesOfUpdate: update).
	Checkpoint reach: #packageManagerCompiled.
	replaced := installed collect: [ :each | { each at: 1. (each at: 2) selector. Behavior methodOf: (each at: 1) at: (each at: 2) selector. renamed includes: each } ].
	named := (renamed collect: [ :each | self keyOfMethod: (each at: 2) selector in: (each at: 1) ]) asArray.
	^ SystemChangeNotifier changing: 1 during: [ | before answer |
		before := RuntimeDiagnostics codeModificationEpoch.
		answer := [ Behavior privateReshape: change asArray ]
			on: InvalidDeclaration, ResourceExhausted do: [ :error |
				error return: (CodeChangeRefusal
					tag: #refused
					text: error messageText asString
					reason: (Behavior nameOf: error class) asSymbol
					properties: properties) ]
			on: CodeChangeConflict do: [ :error | error return: nil ].
		answer isNil ifTrue: [ ^ nil ].
		(answer isKindOf: CodeChangeRefusal) ifTrue: [
			"The event itself counts, so that nothing comes between the number and the change."
			(answer reason == #InvalidDeclaration and: [ changes notNil and: [ aClassUpdate removed notNil and: [ changes removed notEmpty ] ] ]) ifFalse: [ ^ answer ].
			^ (self refusalOf: aClassUpdate users: #() for: aClass to: aDefinition from: aLayoutEpoch) ifNil: [ answer ] ].
		self
			index: [
				self enterClass: aClass.
				(installed collect: [ :each | Behavior instanceSideOf: (each at: 1) ]) asIdentitySet do: [ :each | each == aClass ifFalse: [ self enterClass: each ] ] ]
			retiring: nil
			afterAdvancing: 1
			from: before.
		applied := applied + 1.
		self
			publishChangeOf: aClass
			properties: properties
			lists: (others collect: [ :each | CodeAspect referencesTo: (each at: 2) ]) asSet
			since: before
			warnings: (others collect: [ :each | each at: 3 ])
			changes: (changes ifNotNil: [ :each | each objects: (self objectsIn: answer of: aClass) held: nil users: #() methods: named ])
			methods: replaced ]
]

{ #category : #applying }
PackageManager >> refusalOf: aClassUpdate users: someUsers for: aClass to: aDefinition from: aLayoutEpoch [
	"Why the instance variables of aClass aren't changed as aClassUpdate has it, with the Classification, which
	has the numbers and the methods of now: #compileFailed where someUsers (VariableChanges users), which
	don't come along, have to be corrected, #refused where more objects have a value in a variable that goes
	than somebody was told (ClassUpdate removed). nil where neither is so."
	| counted changes losses texts |
	counted := self
		counted: (self classificationOf: aDefinition package: nil comment: aClassUpdate comment renamed: aClassUpdate renamed against: aClass)
		of: aClass
		to: aDefinition
		renamed: aClassUpdate renamed
		from: aLayoutEpoch.
	counted isLayoutChanging ifFalse: [ ^ someUsers isEmpty ifTrue: [ nil ] ifFalse: [ CodeChangeRefusal tag: #compileFailed text: (self textOfUsers: someUsers) ] ].
	changes := counted changes users: someUsers.
	losses := aClassUpdate removed isNil ifTrue: [ #() ] ifFalse: [ changes lossesBeyond: aClassUpdate removed ].
	texts := OrderedCollection new.
	someUsers isEmpty ifFalse: [ texts add: (self textOfUsers: someUsers) ].
	losses isEmpty ifFalse: [ texts add: (self class textOfLosses: losses) ].
	texts isEmpty ifTrue: [ ^ nil ].
	^ CodeChangeRefusal
		tag: (someUsers isEmpty ifTrue: [ #refused ] ifFalse: [ #compileFailed ])
		text: (texts inject: '' into: [ :text :each | text isEmpty ifTrue: [ each ] ifFalse: [ text, '. ', each ] ])
		reason: nil
		epoch: nil
		properties: #(#instanceVariables)
		classification: (Classification
			kind: counted kind
			properties: counted properties
			newVersionPossible: counted newVersionPossible
			subclasses: counted subclasses
			text: counted text
			reason: counted reason
			changes: changes)
]

{ #category : #applying }
PackageManager >> methods: someMethods for: aClass to: aDefinition package: aPackageName [
	"The methods that come with a change of aClass to aDefinition, as CodeChange class >> methodTriples: has
	them, compiled for the classes after the change, each { behavior. model. source. category }; or the
	refusal of the change. One of a class below aClass names it."
	| own models installed failures |
	own := someMethods select: [ :each | each size = 3 or: [ (each at: 4) == (Behavior nameOf: aClass) asSymbol ] ].
	models := self compiled: own for: aDefinition superclass: (Behavior superclassOf: aClass) package: aPackageName.
	(models isKindOf: CodeChangeRefusal) ifTrue: [ ^ models ].
	installed := OrderedCollection new.
	models with: own do: [ :model :each |
		installed add: { (each at: 1) == #class ifTrue: [ Behavior classOf: aClass ] ifFalse: [ aClass ]. model. each at: 2. self categorySymbolOf: (each at: 3) } ].
	failures := OrderedCollection new.
	someMethods do: [ :each |
		(each size = 3 or: [ (each at: 4) == (Behavior nameOf: aClass) asSymbol ]) ifFalse: [
			| class behavior model |
			class := self boundClassNamed: (each at: 4).
			(class ~~ nil and: [ self is: class atOrBelow: aClass ]) ifFalse: [
				^ self
					refused: (each at: 4) asString, (class == nil ifTrue: [ ' is no class' ] ifFalse: [ ' is not below ', (Behavior nameOf: aClass) asString ]), ': a method that comes with a change of ', (Behavior nameOf: aClass) asString, ' belongs to it or to a class below it. Save any other by itself (save_method)'
					properties: #(#methods) ].
			behavior := (each at: 1) == #class ifTrue: [ Behavior classOf: class ] ifFalse: [ class ].
			model := self model: (each at: 2) of: behavior changing: aClass to: aDefinition.
			(model isKindOf: MethodModel)
				ifTrue: [
					(self isGenerated: model selector in: behavior) ifTrue: [
						^ self refused: 'initializeDeclaredBindings is generated from the class header: declare the class-side variables with their forms instead' properties: #(#initializeDeclaredBindings) ].
					installed add: { behavior. model. each at: 2. self categorySymbolOf: (each at: 3) } ]
				ifFalse: [ failures add: (self describe: each selector: nil inClassNamed: (Behavior nameOf: class) asString), ': ', model ] ] ].
	failures isEmpty ifTrue: [ ^ installed ].
	^ CodeChangeRefusal
		tag: #compileFailed
		text: failures size printString, ' method(s) do not compile for the classes after the change: ', (self listOf: failures)
]

{ #category : #applying }
PackageManager >> methodsThatMean: aDefinition in: aClass but: installed [
	"The methods of aClass and of the classes below it, of either side, that use a class variable or a
	global by the name of a variable that aDefinition adds to aClass, and that mean the variable from now
	on, but those that installed replaces: each { { behavior. model. source. category }. name. warning
	}, compiled for the class after the change. Only the methods of classes bound to their names:
	nobody saves another's. Or the refusal of the change where one doesn't compile, or has no source
	here. The generated initializeDeclaredBindings is none of them (ruleThatMeans:in:)."
	| found failures |
	found := OrderedCollection new.
	failures := OrderedCollection new.
	self usersOf: (self class namesAddedBy: aDefinition to: aClass) atOrBelow: aClass do: [ :name :behavior :selector |
		| before after |
		before := self class meaningOf: name in: (ScopeAnalyser for: behavior).
		after := self class meaningOf: name in: (ScopeAnalyser for: behavior changing: aClass to: aDefinition).
		(before = after
			or: [ (self isGenerated: selector in: behavior)
			or: [ (installed anySatisfy: [ :each | (each at: 1) == behavior and: [ (each at: 2) selector == selector ] ])
			or: [ found anySatisfy: [ :each | (each first at: 1) == behavior and: [ (each first at: 2) selector == selector ] ] ] ] ]) ifFalse: [
				| method text model |
				method := Behavior methodOf: behavior at: selector.
				text := self class textOfMethod: selector in: behavior.
				model := self model: method sourceCode of: behavior changing: aClass to: aDefinition.
				(model isKindOf: MethodModel)
					ifTrue: [ found add: {
						{ behavior. model. method sourceCode. method category isNil ifTrue: [ nil ] ifFalse: [ method category asSymbol ] }.
						name.
						text, ' used the ', (before at: 1), ' ', name asString, ', and means the new ', (after at: 1), ' now' } ]
					ifFalse: [ failures add: text, ': ', model ] ] ].
	failures isEmpty ifTrue: [ ^ found ].
	^ CodeChangeRefusal
		tag: #compileFailed
		text: failures size printString, ' method(s) would mean the new variable instead of what they use by its name, and do not compile so: ', (self listOf: failures)
]

{ #category : #applying }
PackageManager >> usersOf: someNames atOrBelow: aClass do: aBlock [
	"Evaluate aBlock with the name, the behavior and the selector of each method of aClass or of a class
	below it, of either side, that holds a class variable or a global by one of someNames. Classes
	bound to their names alone."
	someNames do: [ :name |
		| held |
		held := Behavior methodsHoldingBindingsNamed: name.
		1 to: held size by: 3 do: [ :index |
			| behavior class |
			behavior := held at: index.
			class := Behavior instanceSideOf: behavior.
			((self is: class atOrBelow: aClass) and: [ self class isBound: class ]) ifTrue: [
				aBlock value: name value: behavior value: (held at: index + 1) ] ] ]
]

{ #category : #applying }
PackageManager >> is: aBehavior atOrBelow: aClass [
	"Whether aBehavior is aClass or a class below it, never a metaclass."
	^ (Behavior isMeta: aBehavior) not and: [ (Behavior withAllSuperclassesOf: aBehavior) anySatisfy: [ :each | each == aClass ] ]
]

{ #category : #applying }
PackageManager >> isGenerated: aSelector in: aBehavior [
	"Whether aSelector names the method of the class side aBehavior that the header's rules make."
	^ aSelector == #initializeDeclaredBindings and: [ Behavior isMeta: aBehavior ]
]

{ #category : #applying }
PackageManager >> ruleThatMeans: aDefinition in: aClass [
	"Why aClass can't get the class variables that aDefinition adds in place, or nil: the rule of a class
	variable of aClass or of a class below it, such as #'local Cache := [ Sizes new ]', uses a class
	variable or a global by the name of a new one. What a rule has made holds the block as it was
	compiled, and no method saved anew would change that."
	self usersOf: (self class namesAddedBy: aDefinition to: aClass) atOrBelow: aClass do: [ :name :behavior :selector |
		((self isGenerated: selector in: behavior)
			and: [ (self class meaningOf: name in: (ScopeAnalyser for: behavior)) ~= (self class meaningOf: name in: (ScopeAnalyser for: behavior changing: aClass to: aDefinition)) ]) ifTrue: [
				^ 'a rule in the header of ', (Behavior nameOf: (Behavior instanceSideOf: behavior)) asString, ' uses the ', ((self class meaningOf: name in: (ScopeAnalyser for: behavior)) at: 1), ' ', name asString, ', and what it has made would go on with that: give the new class variable another name' ] ].
	^ nil
]

{ #category : #applying }
PackageManager >> model: aSourceOrNil of: aBehavior changing: aChangedClass to: aDefinition [
	"aSourceOrNil compiled for aBehavior as it will be with the variables of aDefinition in
	aChangedClass, its class or one above it: the MethodModel, or the failure's text."
	aSourceOrNil isNil ifTrue: [ ^ 'this image keeps no source of it (manytalk build --no-sources)' ].
	^ [ (CodeGenerator
			context: (ScopeAnalyser for: aBehavior changing: aChangedClass to: aDefinition)
			policy: (ScopeAnalyser temporariesPolicyOf: aBehavior)) compileMethod: (Parser parseMethod: aSourceOrNil) ]
		on: Error
		do: [ :error | error return: error messageText asString ]
]

{ #category : #applying }
PackageManager >> propertiesOfUpdate: someAssociations [
	"The header properties (classifiedProperties) that updateOf:to:comment:'s pairs change."
	^ self ordered: (someAssociations collect: [ :each | each key == #classVars ifTrue: [ #classVariables ] ifFalse: [ each key ] ])
]

{ #category : #applying }
PackageManager >> applyClassRemoval: aClassRemoval [
	"ADR-021 C.6: a class of the kernel's packages, or one with subclasses bound to their names, is
	refused; otherwise Smalltalk removeKey: unbinds the name — the binding object keeps its value
	for the compiled code that holds it, the epoch advances once, #classRemoved is published, the
	selector index loses the class's selectors — and the class object is left to reachability,
	retired (§28.6.6)."
	| class subclasses version before |
	class := self boundClassNamed: aClassRemoval className.
	class == nil ifTrue: [ ^ self noClassNamed: aClassRemoval className ].
	(self class isKernelPackage: (Behavior packageOf: class))
		ifTrue: [ ^ self refused: (Behavior nameOf: class), ' belongs to the kernel package ', (Behavior packageOf: class) printString, ': no class of Kernel-*, System or SUnit can be removed' properties: #(#package) ].
	subclasses := self class liveSubclassNamesOf: class.
	subclasses isEmpty
		ifFalse: [ ^ self refused: (Behavior nameOf: class), ' has subclasses (', (self listOf: subclasses), '): remove them first' properties: subclasses ].
	version := self versionOf: class.
	before := RuntimeDiagnostics codeModificationEpoch.
	Smalltalk removeKey: (Behavior nameOf: class) asSymbol.
	self index: [ self withdrawClass: class ] retiring: class afterAdvancing: 1 from: before.
	applied := applied + 1.
	^ CodeChangeResult kind: #classRemoved className: (Behavior nameOf: class) asSymbol classKind: (self class kindOf: class) version: version package: (Behavior packageOf: class) epoch: RuntimeDiagnostics codeModificationEpoch
]

{ #category : #defining }
PackageManager >> applyNewClass: aClassSave definition: aDefinition [
	"ADR-021 C.3's sequence for a class that does not exist — to a program the same definition of one
	that does is no change, for a script that defines its classes at each start finds them there once
	they were saved —: compile every method first — any
	failure refuses before effect —, then privateDefine:, the methods, the class-side initialize,
	privateSealDefined, privateBind, #classDefined."
	| bound superclass problems triples models |
	bound := Smalltalk at: aDefinition name ifAbsent: [ nil ].
	bound == nil ifFalse: [
		((Behavior isClass: bound) and: [ ChangeJournal isThroughTools not and: [ self isDefined: bound as: aDefinition by: aClassSave ] ]) ifTrue: [
			^ CodeChangeResult kind: #noChange className: aDefinition name classKind: (self class kindOf: bound) version: (self versionOf: bound) package: aClassSave package epoch: RuntimeDiagnostics codeModificationEpoch ].
		^ (Behavior isClass: bound)
			ifTrue: [ CodeChangeRefusal
				tag: #refused
				text: 'a class named ', aDefinition name printString, ' exists: a ClassUpdate changes its header, a ClassSave with newVersion: true defines its new version'
				reason: nil
				epoch: nil
				properties: #(#name)
				classification: (self classificationOf: aDefinition package: aClassSave package comment: aClassSave comment against: bound) ]
			ifFalse: [ self refused: aDefinition name printString, ' names a global that is not a class' properties: #(#name) ] ].
	(ChangeJournal isThroughTools ifTrue: [ self inCapitals: aDefinition name among: (self classNamesInPackage: aClassSave package) ] ifFalse: [ nil ]) ifNotNil: [ :other |
		^ self refused: 'a class of ', aClassSave package asString, ' can not be called `', aDefinition name asString, '`: on a Mac and on Windows, where capitals in the names of files don''t count, its file would be that of ', other asString, '. Give it another name' properties: #(#name) ].
	superclass := self boundClassNamed: aDefinition superclassName.
	superclass == nil ifTrue: [ ^ CodeChangeRefusal tag: #notFound text: 'no class named ', aDefinition superclassName printString, ' to define ', aDefinition name printString, ' under' ].
	problems := self class valueProblemsOf: aDefinition superclass: superclass.
	problems isEmpty ifFalse: [
		^ self
			refused: (self listOf: (problems collect: [ :each | each at: 2 ]))
			properties: (self ordered: (problems collect: [ :each | each at: 1 ])) ].
	triples := self methodsOfSave: aClassSave.
	models := self compiled: triples for: aDefinition superclass: superclass package: aClassSave package.
	(models isKindOf: CodeChangeRefusal) ifTrue: [ ^ models ].
	Checkpoint reach: #packageManagerCompiled.
	^ SystemChangeNotifier changing: triples size + 2 during: [ | before class |
		before := RuntimeDiagnostics codeModificationEpoch.
		class := Behavior privateDefine: (self defineArgumentOf: aDefinition package: aClassSave package comment: (self commentOf: aClassSave definition: aDefinition)).
		self complete: class with: models sources: triples sent: triples size kind: #classDefined version: 1 from: before replacing: nil ]
]

{ #category : #defining }
PackageManager >> applyNewVersion: aClassSave definition: aDefinition [
	"ADR-021 C.5's workflow: the class bound to the header's name replaced by a new class of the
	new definition — refused when the classifier refuses the header, for a class with subclasses
	or of the kernel and in an image without sources —; every method of the old class and
	metaclass recompiled from its sourceCode against the new definition first, every failure listed
	before any effect; then classDefine under the bound name, the methods, the class-side
	initialize, privateSealDefined, privateBind rebinding the name, #classVersioned; the old class
	retired."
	| old classification superclass triples models warnings |
	old := self boundClassNamed: aDefinition name.
	old == nil ifTrue: [ ^ CodeChangeRefusal tag: #notFound text: 'no class named ', aDefinition name printString, ' to make a new version of' ].
	"The objects that exist keep the old class, so nobody has to say what becomes of their variables."
	classification := self classificationOf: aDefinition package: aClassSave package comment: aClassSave comment renamed: (aDefinition instanceVariables asArray = (self class instanceVariablesOf: old) ifTrue: [ nil ] ifFalse: [ #() ]) against: old.
	(classification isRefused or: [ (self whyNoNewVersionOf: old definition: aDefinition subclasses: classification subclasses kernel: (self class isKernelPackage: (Behavior packageOf: old))) notNil ])
		ifTrue: [ ^ self newVersionRefusalFor: classification definition: aDefinition of: old ].
	superclass := self boundClassNamed: aDefinition superclassName.
	superclass == nil ifTrue: [ ^ CodeChangeRefusal tag: #notFound text: 'no class named ', aDefinition superclassName printString, ' to define the new version of ', aDefinition name printString, ' under' ].
	triples := self methodsOfNewVersionOf: old save: aClassSave.
	models := self compiled: triples for: aDefinition superclass: superclass package: aClassSave package.
	(models isKindOf: CodeChangeRefusal) ifTrue: [ ^ models ].
	warnings := self meaningsChangedFrom: old to: aDefinition superclass: superclass models: (models copyFrom: 1 to: models size - (self methodsOfSave: aClassSave) size) triples: triples.
	(self class layoutAdviceOf: old) isNil ifFalse: [
		warnings addFirst: (self textOfTwoClassesNamed: (Behavior nameOf: old) asString) ].
	Checkpoint reach: #packageManagerCompiled.
	^ SystemChangeNotifier changing: triples size + 2 during: [ | before class |
		before := RuntimeDiagnostics codeModificationEpoch.
		class := Behavior privateDefine: (self defineArgumentOf: aDefinition package: aClassSave package comment: (self commentOf: aClassSave definition: aDefinition)).
		self warnings: warnings asArray of: (self complete: class with: models sources: triples sent: (self methodsOfSave: aClassSave) size kind: #classVersioned version: (self versionOf: old) + 1 from: before replacing: old) ]
]

{ #category : #defining }
PackageManager >> warnings: someStrings of: aResult [
	"aResult, the answer to a new version, with the warnings someStrings."
	(someStrings isEmpty or: [ aResult isRefusal ]) ifTrue: [ ^ aResult ].
	^ CodeChangeResult
		kind: aResult kind
		className: aResult className
		classKind: aResult classKind
		version: aResult version
		package: aResult package
		epoch: aResult epoch
		warnings: someStrings
		changes: nil
]

{ #category : #defining }
PackageManager >> textOfTwoClassesNamed: aString [
	"What a second class of the name aString means where the class's objects are kept beside the image (layoutAdviceOf:)."
	^ 'there are two classes named ', aString, ' now, and the objects that exist keep the old one. A home looks its classes up by name once, as it starts: one that runs goes on with the old ', aString
]

{ #category : #defining }
PackageManager >> meaningsChangedFrom: aClass to: aDefinition superclass: aSuperclass models: models triples: triples [
	"A warning for each method of aClass that means something else by a name in its new version, which
	aDefinition describes under aSuperclass: a class variable or an instance variable left out of the
	header while a global or an inherited variable has its name, or one that is new and has the name of
	what the method used. models are the methods compiled anew from the old class's sources, the first
	of triples; a method that the save brings says what it means itself."
	| warnings |
	warnings := OrderedCollection new.
	#(#instance #class) do: [ :side |
		| behavior before after slots held |
		behavior := side == #class ifTrue: [ Behavior classOf: aClass ] ifFalse: [ aClass ].
		before := ScopeAnalyser for: behavior.
		after := ScopeAnalyser forDefinition: aDefinition superclass: aSuperclass meta: side == #class.
		"A new instance variable leaves no reference in the model: who uses it is found by what it held."
		slots := after instanceVariables reject: [ :name | before instanceVariables includes: name ].
		held := Dictionary new.
		slots do: [ :name |
			| found |
			found := Behavior methodsHoldingBindingsNamed: name.
			1 to: found size by: 3 do: [ :index |
				(found at: index) == behavior ifTrue: [
					(held at: (found at: index + 1) ifAbsentPut: [ OrderedCollection new ]) add: name ] ] ].
		models doWithIndex: [ :model :index |
			((triples at: index) at: 1) == side ifTrue: [
				((self class namesBoundIn: model) , (held at: model selector ifAbsent: [ #() ])) asSet asArray sorted do: [ :name |
					| was is |
					was := self class meaningOf: name in: before.
					is := self class meaningOf: name in: after.
					was = is ifFalse: [
						warnings add: (self class textOfMethod: model selector in: behavior), ' used the ', (was at: 1), ' ', name asString, ', and means the ', (is at: 1),
							(((is at: 2) isNil or: [ (is at: 2) == aDefinition name ]) ifTrue: [ '' ] ifFalse: [ ' of ', (is at: 2) asString ]), ' now' ] ] ] ] ].
	^ warnings
]

{ #category : #defining }
PackageManager >> complete: aClass with: models sources: triples sent: aCount kind: aKind version: anInteger from: anEpoch replacing: anOldClassOrNil [
	"C.3's sequence after privateDefine:: the methods installed by the install primitive (the class's
	own change record covers them: privateAddSelector:withMethod:), the class-side initialize when the class side defines one —
	its failure abandons the definition: refused with the exception's text, C.8's sentence added
	for ADR-011 E.3's BoundaryViolation, the class left unbound, announced as #classDeclared —,
	privateSealDefined, privateBind (binding the name, or rebinding it for a new version, whose old
	class is retired), the selector index, the change record, which covers the models size + 2
	advances (slice WS-MV1). anEpoch is the code-modification epoch read before privateDefine:, which
	advanced it once, as each install and privateBind do and privateSealDefined does not: the index
	enters the class's selectors under its name, after the old version's left (anOldClassOrNil),
	when the epoch moved by exactly that many — a class-side initialize that changed code leaves the
	index to the next query's walk, as an abandoned definition does.
	The last aCount of the triples came with the request, and the record names them as its sender's
	(SystemChange newMethods). The others of a new version are the old one's, compiled anew, and stay
	whose they were."
	| pairs |
	pairs := OrderedCollection new.
	models with: triples do: [ :model :triple |
		| behavior method |
		behavior := (triple at: 1) == #class ifTrue: [ (Behavior classOf: aClass) ] ifFalse: [ aClass ].
		method := model privateAssembleIn: behavior source: (triple at: 2) category: (self categorySymbolOf: (triple at: 3)).
		Behavior privateIn: behavior addSelector: method selector withMethod: method.
		pairs add: { triple at: 1. method selector } ].
	((Behavior classOf: aClass) includesSelector: #initialize) ifTrue: [
		[ aClass initialize ] on: Error do: [ :e | ^ self abandoned: aClass by: e since: anEpoch advances: models size + 1 ] ].
	Behavior privateSealDefined: aClass.
	Behavior privateBind: aClass.
	self
		index: [
			anOldClassOrNil == nil ifFalse: [ self withdrawClass: anOldClassOrNil ].
			self enterClass: aClass ]
		retiring: anOldClassOrNil
		afterAdvancing: models size + 2
		from: anEpoch.
	anInteger = 1 ifFalse: [ versions at: aClass put: anInteger ].
	applied := applied + 1.
	^ self
		publishClass: aKind
		of: aClass
		replacing: anOldClassOrNil
		since: anEpoch
		advances: models size + 2
		newMethods: (pairs copyFrom: pairs size - aCount + 1 to: pairs size)
]

{ #category : #defining }
PackageManager >> abandoned: aClass by: anError since: anEpoch advances: anInteger [
	"An abandoned definition (ADR-021 C.3): its class-side initialize failed, so the class stays
	unbound and unlinked in the class table, never listed; the refusal carries the exception's
	text — and C.8's sentence when ADR-011 E.3 refused a class-side store of a fresh identity
	object, which passes at boot and not at run time. The unbound class is announced as
	#classDeclared, covering the anInteger advances its definition and installations made from
	anEpoch, so that the notifier counts them (slice WS-MV1). The handler
	runs under the domain initialize selected; where a region it sealed or handed over refuses every
	allocation (section 4.12.2), the refusal is built in the turn's default domain (AllocationDomain
	reporting:)."
	^ AllocationDomain reporting: [ | refusal |
		SystemChangeNotifier notify: (SystemChange kind: #classDeclared ofClass: aClass since: anEpoch advances: anInteger).
		refusal := self refusalFor: anError concerning: nil.
		(anError isKindOf: BoundaryViolation)
			ifFalse: [ refusal ]
			ifTrue: [
				CodeChangeRefusal
					tag: #refused
					text: refusal text , '; ' , self class classSideStateText
					reason: refusal reason
					properties: nil ] ]
]

{ #category : #defining }
PackageManager >> methodsOfSave: aClassSave [
	"The { side. source. category } triples a ClassSave defines its class with (its factory checked
	them); a class-side initializeDeclaredBindings is refused when compiled (classDefine generates
	it from the header, B7.1's Duplicate rule)."
	^ (aClassSave methods collect: [ :each | each size = 3 ifTrue: [ each ] ifFalse: [ (each copyFrom: 1 to: 3) asReadOnlyCopy ] ]) asArray
]

{ #category : #defining }
PackageManager >> methodsOfNewVersionOf: aClass save: aClassSave [
	"The triples of a new version: every method of the old class and metaclass from its source
	(the generated initializeDeclaredBindings left out), but those the save's own methods replace —
	the same side and selector —, then the save's."
	| saved replaced |
	saved := self methodsOfSave: aClassSave.
	replaced := Set new.
	saved do: [ :triple |
		([ Parser parseMethod: (triple at: 2) ] on: Error do: [ :error | error return: nil ]) ifNotNil: [ :node |
			replaced add: (triple at: 1) -> node selector ] ].
	^ (((self class sourcesOf: aClass)
		reject: [ :entry | replaced includes: (entry at: 1) -> (entry at: 2) ])
		collect: [ :entry | (Array with: (entry at: 1) with: (entry at: 3) with: (entry at: 4)) asReadOnlyCopy ])
		, saved
]

{ #category : #defining }
PackageManager >> compiled: triples for: aDefinition superclass: aSuperclass package: aPackageName [
	"The MethodModels of triples compiled against aDefinition under the package's temporaries
	policy (compiledAll:definition:superclass:policy:), or the refusal of the whole definition
	before effect: compileFailed listing every failure, or refused for a class-side
	initializeDeclaredBindings or a protected selector of a value class. ADR-021 F.1."
	| results failures |
	results := self class compiledAll: triples definition: aDefinition superclass: aSuperclass policy: (ScopeAnalyser temporariesPolicyOfPackage: aPackageName).
	failures := OrderedCollection new.
	results doWithIndex: [ :each :index |
		(each isKindOf: MethodModel) ifFalse: [
			failures add: (self describe: (triples at: index) selector: (each at: 1) in: aDefinition) , ': ' , (each at: 2) ] ].
	failures isEmpty ifFalse: [
		^ CodeChangeRefusal
			tag: #compileFailed
			text: failures size printString , ' method(s) of ' , aDefinition name asString , ' do not compile against its definition: ' , (self listOf: failures) ].
	results with: triples do: [ :model :triple |
		((triple at: 1) == #class and: [ model selector == #initializeDeclaredBindings ]) ifTrue: [
			^ self refused: 'initializeDeclaredBindings is generated from the class header: declare the class-side variables with their forms instead' properties: #(#initializeDeclaredBindings) ].
		((triple at: 1) == #instance and: [ aDefinition isValueClass and: [ Behavior protectedValueSelectors includes: model selector ] ]) ifTrue: [
			^ CodeChangeRefusal
				tag: #refused
				text: 'ProtectedSemanticsError: ' , model selector printString , ' is a protected semantic operation of a value class'
				reason: #ProtectedSemanticsError
				properties: { model selector } ] ].
	^ results
]

{ #category : #defining }
PackageManager >> describe: aTriple selector: aSelectorOrNil in: aDefinition [
	"Foo>>bar or Foo class>>bar for a failure's report."
	^ self describe: aTriple selector: aSelectorOrNil inClassNamed: aDefinition name asString
]

{ #category : #defining }
PackageManager >> describe: aTriple selector: aSelectorOrNil inClassNamed: aString [
	"The same of a method of the class aString names. One that doesn't parse is told by how it begins."
	| selector beginning |
	selector := aSelectorOrNil ifNil: [ [ (Parser parseMethod: (aTriple at: 2)) selector ] on: Error do: [ :error | error return: nil ] ].
	beginning := (aTriple at: 2) asString lines inject: '' into: [ :first :each | first isEmpty ifTrue: [ each trimBoth ] ifFalse: [ first ] ].
	^ aString , ((aTriple at: 1) == #class ifTrue: [ ' class' ] ifFalse: [ '' ]) , '>>'
		, (selector isNil
			ifTrue: [ '(the method that begins with "' , (beginning copyFrom: 1 to: (beginning size min: 60)) , '" and does not parse)' ]
			ifFalse: [ selector asString ])
]

{ #category : #defining }
PackageManager >> defineArgumentOf: aDefinition package: aPackageName comment: aCommentOrNil [
	"The argument of Behavior primDefine: built from Kernel-Compiler's ClassDefinition (ADR-021's
	notes of slice A11.1): #instVars for an identity class, #fields, #constraints and, when the
	header names one, #equalityKey for a value class — classDefine makes the default key of every
	field, the inherited ones too (§1.7.1) —, the #fields of an abstract value class, which
	classDefine refuses (C.3), the class-side declarations as { name. form. rule } with the rule's
	source text, never evaluated, #type when it is not #normal (classDefine refuses the shapes no run-time
	class may have), #escapeSchema and #exportProjection as pairs, #domain when the header names one
	(classDefine refuses it: §1.8), the package and the comment; the header's other extra keys
	(#exportDescriber, ...) are data the class does not keep."
	| pairs schema projection |
	pairs := OrderedCollection new.
	pairs add: #name -> aDefinition name.
	pairs add: #superclass -> aDefinition superclassName.
	pairs add: #kind -> aDefinition kind.
	aDefinition type == #normal ifFalse: [ pairs add: #type -> aDefinition type ].
	aDefinition isValueClass
		ifTrue: [
			aDefinition kind == #value ifTrue: [
				aDefinition equalityKey isNil ifFalse: [ pairs add: #equalityKey -> aDefinition equalityKey ].
				aDefinition constraints isEmpty ifFalse: [ pairs add: #constraints -> aDefinition constraints ] ].
			aDefinition fields isEmpty ifFalse: [ pairs add: #fields -> aDefinition fields ] ]
		ifFalse: [ pairs add: #instVars -> aDefinition instanceVariables ].
	pairs add: #classVars -> (aDefinition classVariables collect: [ :each | self declarationOf: each ]) asArray.
	pairs add: #classInstVars -> (aDefinition classInstanceVariables collect: [ :each | self declarationOf: each ]) asArray.
	aDefinition category isNil ifFalse: [ pairs add: #category -> aDefinition category ].
	pairs add: #package -> aPackageName.
	aCommentOrNil isNil ifFalse: [ pairs add: #comment -> aCommentOrNil ].
	aDefinition domain isNil ifFalse: [ pairs add: #domain -> aDefinition domain ].
	schema := aDefinition escapeSchema.
	schema isNil ifFalse: [
		pairs add: #escapeSchema -> {
			#tag -> schema tag.
			#delivery -> schema delivery.
			#fields -> schema fields.
			#omitting -> schema omitting.
			#causalLimit -> schema causalLimit.
			#resumption -> schema resumption.
			#summary -> schema summary } ].
	projection := aDefinition exportProjection.
	projection isNil ifFalse: [
		pairs add: #exportProjection -> { #fields -> projection fields. #limits -> projection limits } ].
	^ pairs asArray
]

{ #category : #defining }
PackageManager >> declarationOf: aVariableDeclaration [
	"A class-side declaration as classDefine and classUpdate take it: { name. form } or { name.
	form. rule } with the rule's source text (VariableDeclaration's fields as they are)."
	^ aVariableDeclaration rule isNil
		ifTrue: [ Array with: aVariableDeclaration name with: aVariableDeclaration form ]
		ifFalse: [ Array with: aVariableDeclaration name with: aVariableDeclaration form with: aVariableDeclaration rule ]
]

{ #category : #defining }
PackageManager >> commentOf: aClassSave definition: aDefinition [
	"The class comment: the change's, else the header's leading comment or #comment."
	^ aClassSave comment isNil ifTrue: [ aDefinition comment ] ifFalse: [ aClassSave comment ]
]

{ #category : #defining }
PackageManager >> updateOf: aClass to: aDefinition comment: aCommentOrNil [
	"The argument of Class >> primUpdate: for an ordinary header change (ADR-021 C.3, C.4): only
	what changes — the comment, the category, the package (the header's #package), the class
	variables the header adds, each { name. form } or { name. form. rule }."
	| pairs comment package names added |
	pairs := OrderedCollection new.
	comment := aCommentOrNil isNil ifTrue: [ aDefinition comment ] ifFalse: [ aCommentOrNil ].
	(comment notNil and: [ comment ~= (Behavior commentOf: aClass) ]) ifTrue: [ pairs add: #comment -> comment ].
	(self class categoryOf: aClass) = aDefinition category ifFalse: [ pairs add: #category -> aDefinition category ].
	package := self packageOf: aDefinition explicit: nil for: aClass.
	package = (Behavior packageOf: aClass) ifFalse: [ pairs add: #package -> package ].
	names := (Behavior classVariableNamesOf: aClass) collect: [ :each | each asSymbol ].
	added := aDefinition classVariables reject: [ :each | names includes: each name asSymbol ].
	added isEmpty ifFalse: [ pairs add: #classVars -> (added collect: [ :each | self declarationOf: each ]) asArray ].
	^ pairs asArray
]

{ #category : #classifying }
PackageManager >> classify: aDefinition package: aPackageNameOrNil renamed: pairsOrNil against: aClass [
	"A request (ADR-021 C.4): the Classification of aDefinition against aClass, read in my turn —
	a dry run, nothing changes. Since slice WS-MV6 of plain data alone (isPlainDefinition:, a
	class told without a message to it): InvalidArgument otherwise."
	| epoch |
	(self class isPlainDefinition: aDefinition) ifFalse: [ ^ InvalidArgument signal: 'classify:package:against: takes a ClassDefinition of plain data' ].
	(aPackageNameOrNil == nil or: [ self isPlainName: aPackageNameOrNil ]) ifFalse: [ ^ InvalidArgument signal: 'classify:package:against: takes a package name or nil' ].
	(SystemChange isPlainData: pairsOrNil) ifFalse: [ ^ InvalidArgument signal: 'classify:package:renamed:against: takes { old. new } pairs or nil' ].
	(Behavior isClass: aClass) ifFalse: [ ^ InvalidArgument signal: 'classify:package:against: takes a class' ].
	epoch := RuntimeDiagnostics layoutEpoch.
	^ self
		counted: (self classificationOf: aDefinition package: aPackageNameOrNil comment: nil renamed: pairsOrNil against: aClass)
		of: aClass
		to: aDefinition
		renamed: pairsOrNil
		from: epoch
]

{ #category : #classifying }
PackageManager >> classificationOf: aDefinition package: aPackageNameOrNil comment: aCommentOrNil against: aClass [
	"The classification where nobody has said whether an instance variable gets another name."
	^ self classificationOf: aDefinition package: aPackageNameOrNil comment: aCommentOrNil renamed: nil against: aClass
]

{ #category : #classifying }
PackageManager >> classificationOf: aDefinition package: aPackageNameOrNil comment: aCommentOrNil renamed: pairsOrNil against: aClass [
	"ADR-021 C.4's table, row by row, against aClass's reflective state — the comparison B.4's
	headers leg makes —: what is refused, what is descriptor-changing, what is ordinary; the
	kernel's packages beyond their comment and category refused; then the kind, the deciding
	properties, newVersionPossible, the subclasses and the text."
	| refused changing ordinary reasons superclass oldPackage newPackage comment kernel subclasses kind properties noVersion advice rule layout changes |
	refused := OrderedCollection new.
	changing := OrderedCollection new.
	ordinary := OrderedCollection new.
	reasons := OrderedCollection new.
	aDefinition name == (Behavior nameOf: aClass) asSymbol ifFalse: [
		refused add: #name.
		reasons add: 'a rename is refused: define the class under its new name and remove the old one' ].
	(self class superclassNameOf: aClass) == aDefinition superclassName ifFalse: [
		self classifySuperclass: aDefinition superclassName refused: refused changing: changing reasons: reasons ].
	(self class kindOf: aClass) == aDefinition kind ifFalse: [ changing add: #kind ].
	(self class shapeOfType: aDefinition type) == (Behavior instanceShapeOf: aClass) ifFalse: [
		((self class definableTypesOf: aDefinition kind) includes: aDefinition type)
			ifTrue: [ changing add: #type ]
			ifFalse: [
				refused add: #type.
				reasons add: 'no class of #type ', aDefinition type printString, ' and kind ', aDefinition kind printString, ' is defined at run time' ] ].
	(self class instanceVariablesOf: aClass) = aDefinition instanceVariables asArray
		ifFalse: [ changing add: #instanceVariables ]
		ifTrue: [
			(pairsOrNil isNil or: [ pairsOrNil isEmpty ]) ifFalse: [
				refused add: #instanceVariables.
				reasons add: 'renamed says ', ((pairsOrNil at: 1) at: 1) asString, ' -> ', ((pairsOrNil at: 1) at: 2) asString, ', and the header has the variables that ', (Behavior nameOf: aClass) asString, ' has already: write the new name in the place of the old one' ] ].
	(self class fieldsOf: aClass) = aDefinition fields asArray ifFalse: [ changing add: #fields ].
	superclass := (self class superclassNameOf: aClass) == aDefinition superclassName
		ifTrue: [ Behavior superclassOf: aClass ]
		ifFalse: [ self boundClassNamed: aDefinition superclassName ].
	"Under a superclass that is bound to no class, which is refused above, no field is known."
	(superclass == nil and: [ aDefinition superclassName notNil ]) ifFalse: [
		(self class equalityKeyOf: aClass) = (self class equalityKeyOfDefinition: aDefinition superclass: superclass) ifFalse: [ changing add: #equalityKey ].
		(self class valueProblemsOf: aDefinition superclass: superclass) do: [ :each |
			refused add: (each at: 1).
			reasons add: (each at: 2) ] ].
	(self class constraintsOf: aClass) = (self class constraintsOfDefinition: aDefinition) ifFalse: [ changing add: #constraints ].
	(self class domainOf: aClass) = aDefinition domain ifFalse: [
		refused add: #domain.
		reasons add: 'a privileged equality domain (#domain) is never declared or changed at run time' ].
	(self class schemaOf: aClass) = (self class schemaOfDefinition: aDefinition) ifFalse: [ changing add: #escapeSchema ].
	(self class projectionOf: aClass) = (self class projectionOfDefinition: aDefinition) ifFalse: [ changing add: #exportProjection ].
	self classifyClassSideOf: aClass to: aDefinition changing: changing ordinary: ordinary.
	(self class classSideClashIn: aClass with: aDefinition) ifNotNil: [ :text |
		refused add: #classVariables.
		reasons add: text ].
	rule := ((changing includes: #classVariables) or: [ refused includes: #classVariables ]) ifTrue: [ nil ] ifFalse: [ self ruleThatMeans: aDefinition in: aClass ].
	rule isNil ifFalse: [ changing add: #classVariables. ordinary remove: #classVariables ifAbsent: [ nil ] ].
	oldPackage := Behavior packageOf: aClass.
	newPackage := self packageOf: aDefinition explicit: aPackageNameOrNil for: aClass.
	newPackage = oldPackage ifFalse: [
		self classifyPackage: oldPackage to: newPackage refused: refused changing: changing ordinary: ordinary reasons: reasons ].
	(self class categoryOf: aClass) = aDefinition category ifFalse: [ ordinary add: #category ].
	comment := aCommentOrNil isNil ifTrue: [ aDefinition comment ] ifFalse: [ aCommentOrNil ].
	(comment notNil and: [ comment ~= (Behavior commentOf: aClass) ]) ifTrue: [ ordinary add: #comment ].
	kernel := (self class isKernelPackage: oldPackage) or: [ self class isKernelPackage: newPackage ].
	kernel ifTrue: [
		| beyond |
		beyond := (changing , ordinary) reject: [ :each | #(#comment #category) includes: each ].
		beyond isEmpty ifFalse: [
			refused addAll: beyond.
			reasons add: (Behavior nameOf: aClass), ' belongs to the kernel package ', (oldPackage isNil ifTrue: [ newPackage ] ifFalse: [ oldPackage ]) printString, ': only the comment and the category of a class of Kernel-*, System or SUnit can be changed' ] ].
	"Objects that are kept beside the image get neither other variables nor a second class of their
	name unasked; an ordinary class that gets new variables and nothing else may take them in place."
	advice := (kernel or: [ changing isEmpty ]) ifTrue: [ nil ] ifFalse: [ self class layoutAdviceOf: aClass ].
	layout := (refused isEmpty and: [ kernel not and: [ advice isNil and: [ changing size = 1 and: [ changing first == #instanceVariables ] ] ] ])
		ifTrue: [ self class layoutChangeOf: aClass to: aDefinition instanceVariables renamed: pairsOrNil ]
		ifFalse: [ { #descriptorChanging. advice ifNil: [ rule ]. nil } ].
	(layout at: 1) == #refused ifTrue: [
		refused add: #instanceVariables.
		reasons add: (layout at: 2) ].
	kind := refused isEmpty
		ifTrue: [ changing isEmpty
			ifTrue: [ ordinary isEmpty ifTrue: [ #noChange ] ifFalse: [ #ordinary ] ]
			ifFalse: [ layout at: 1 ] ]
		ifFalse: [ #refused ].
	properties := self ordered: (kind == #refused
		ifTrue: [ refused ]
		ifFalse: [ changing isEmpty ifTrue: [ ordinary ] ifFalse: [ changing ] ]).
	subclasses := self class liveSubclassNamesOf: aClass.
	changes := (layout at: 3) ifNotNil: [ :each | self withUsers: each in: aClass to: aDefinition ].
	noVersion := kind == #refused ifTrue: [ nil ] ifFalse: [ self whyNoNewVersionOf: aClass definition: aDefinition subclasses: subclasses kernel: kernel ].
	^ Classification
		kind: kind
		properties: properties
		newVersionPossible: (kind ~~ #refused and: [ noVersion isNil and: [ advice isNil ] ])
		subclasses: subclasses
		text: (kind == #layoutChanging
			ifTrue: [ self textOfLayoutChange: changes ]
			ifFalse: [ self textOf: kind properties: properties reasons: reasons reason: (layout at: 2) noVersion: noVersion for: aClass ])
		reason: (kind == #descriptorChanging ifTrue: [ layout at: 2 ] ifFalse: [ nil ])
		changes: changes
]

{ #category : #classifying }
PackageManager >> counted: aClassification of: aClass to: aDefinition renamed: pairsOrNil from: aLayoutEpoch [
	"aClassification, a dry run's, with the numbers of the objects that the change would reach and of those
	that would lose something. Only one that changes the variables in place is asked further, or would
	as soon as somebody says whether one of them is a new one: the runtime carries it as far as the last
	point at which it can be refused, and changes nothing (Behavior class >> privateReshape: with
	#check). What refuses it there refuses the header."
	| answer counted |
	aClassification changes isNil ifTrue: [ ^ aClassification ].
	answer := [ Behavior privateReshape: {
			#classes -> { { aClass. aDefinition instanceVariables asArray } }.
			#renamed -> (self class renamedEntries: pairsOrNil of: aClass).
			#layoutEpoch -> aLayoutEpoch.
			#check -> true } ]
		on: InvalidDeclaration, ResourceExhausted do: [ :error | error return: error messageText asString ]
		on: CodeChangeConflict do: [ :error | error return: nil ].
	answer isNil ifTrue: [ ^ aClassification ].
	answer isString ifTrue: [
		^ Classification
			kind: #refused
			properties: aClassification properties
			newVersionPossible: false
			subclasses: aClassification subclasses
			text: answer ].
	counted := aClassification changes
		objects: (self objectsIn: answer of: aClass)
		held: (aClassification changes removed withIndexCollect: [ :each :index | answer inject: 0 into: [ :sum :entry | sum + ((entry at: 4) at: index) ] ])
		users: aClassification changes users
		methods: aClassification changes methods.
	^ Classification
		kind: aClassification kind
		properties: aClassification properties
		newVersionPossible: aClassification newVersionPossible
		subclasses: aClassification subclasses
		text: (counted isOpen ifTrue: [ self class textOfOpen: counted ] ifFalse: [ self textOfLayoutChange: counted ])
		reason: nil
		changes: counted
]

{ #category : #requests }
PackageManager >> objectsOfPackages: someNames [
	"A request (the class side's): the event of a layout change as far as its last check (#check), of every class of the packages with one variable more, which it never gets: the check counts the objects that it would reach. A class that could get none (layoutChangeOf:to:renamed:), a value's for example, isn't counted."
	| changes counts |
	(SystemChange isPlainData: someNames) ifFalse: [ ^ #() ].
	changes := OrderedCollection new.
	(someNames reject: [ :each | self class isKernelPackage: each ]) do: [ :package |
		(self classNamesInPackage: package) do: [ :name |
			(self boundClassNamed: name) ifNotNil: [ :class |
				| variables |
				variables := (self class instanceVariablesOf: class), { ('counted', changes size printString) asSymbol }.
				((self class layoutChangeOf: class to: variables renamed: nil) at: 1) == #layoutChanging ifTrue: [ changes add: { class. variables } ] ] ] ].
	changes isEmpty ifTrue: [ ^ #() ].
	counts := Dictionary new.
	(Behavior privateReshape: {
		#classes -> changes asArray.
		#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
		#check -> true }) do: [ :each |
			| name |
			name := (Behavior nameOf: (each at: 1)) asSymbol.
			counts at: name put: (counts at: name ifAbsent: [ 0 ]) + (each at: 2) ].
	^ ((counts associations select: [ :each | each value > 0 ]) collect: [ :each | { each key. each value } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #classifying }
PackageManager >> objectsIn: anArray of: aClass [
	"{ className. count } for each class that has objects in privateReshape:'s answer, which has an entry for
	each class at or below aClass: aClass first. A former version of a class has its name and counts with it."
	| names counts |
	names := OrderedCollection with: (Behavior nameOf: aClass) asSymbol.
	counts := Dictionary new.
	anArray do: [ :each |
		| name |
		name := (Behavior nameOf: (each at: 1)) asSymbol.
		(names includes: name) ifFalse: [ names add: name ].
		counts at: name put: (counts at: name ifAbsent: [ 0 ]) + (each at: 2) ].
	^ ((names select: [ :each | (counts at: each ifAbsent: [ 0 ]) > 0 ]) collect: [ :each | { each. counts at: each } ]) asArray
]

{ #category : #classifying }
PackageManager >> classifySuperclass: aNameOrNil refused: refused changing: changing reasons: reasons [
	"A changed superclass: Object itself is refused (§1's roots, F.7: ValueObject, IdentityObject
	and RemoteObject, ADR-T01's decision T10), a name bound to no class
	refused, any other class descriptor-changing. ADR-T01 B.1."
	aNameOrNil == #Object ifTrue: [
		refused add: #superclass.
		^ reasons add: 'Object has only ValueObject, IdentityObject and RemoteObject as direct subclasses: a class is a subclass of IdentityObject, ValueObject or RemoteObject' ].
	(self boundClassNamed: aNameOrNil) == nil ifTrue: [
		refused add: #superclass.
		^ reasons add: 'no class named ', aNameOrNil printString, ' to be the superclass' ].
	changing add: #superclass
]

{ #category : #classifying }
PackageManager >> classifyClassSideOf: aClass to: aDefinition changing: changing ordinary: ordinary [
	"The class-side declarations: a class variable added (with its form) is ordinary; one removed,
	or its form or rule changed, descriptor-changing (methods were compiled against it, its
	facility was built from its rule); the order of the class variables is no property (bindings
	are named). Any change of the class-side instance variables is descriptor-changing: the class
	object's layout cannot grow in place (Class >> primUpdate:, ADR-021's notes of slice A11.1)."
	| rules current proposed currentNames proposedNames |
	rules := self class declaredRulesOf: aClass.
	current := self class declarationsOf: (Behavior classVariableNamesOf: aClass) in: aClass rules: rules.
	proposed := self class declarationsOfDefinition: aDefinition classVariables.
	currentNames := current collect: [ :each | each at: 1 ].
	proposedNames := proposed collect: [ :each | each at: 1 ].
	((current anySatisfy: [ :each | (proposed includes: each) not ])
		or: [ proposedNames size ~= proposedNames asSet size ])
		ifTrue: [ changing add: #classVariables ]
		ifFalse: [ (proposedNames anySatisfy: [ :each | (currentNames includes: each) not ]) ifTrue: [ ordinary add: #classVariables ] ].
	(self class declarationsOf: (Behavior instanceVariableNamesOf: (Behavior classOf: aClass)) in: aClass rules: rules)
		= (self class declarationsOfDefinition: aDefinition classInstanceVariables)
		ifFalse: [ changing add: #classInstanceVariables ]
]

{ #category : #classifying }
PackageManager >> classifyPackage: anOldName to: aNewName refused: refused changing: changing ordinary: ordinary reasons: reasons [
	"A changed package: one my registry does not hold is refused (a class goes into an existing
	package only); one whose #temporaries and #classVariables policies equal the old one's is
	ordinary; otherwise descriptor-changing — the methods were compiled under the old policies,
	and a new version recompiles them (policyChangeFrom:to:)."
	| newRecord oldRecord |
	newRecord := packages at: aNewName ifAbsent: [ nil ].
	newRecord isNil ifTrue: [
		refused add: #package.
		^ reasons add: 'no package named ', aNewName printString, ' (define it first)' ].
	oldRecord := packages at: anOldName ifAbsent: [ nil ].
	(self class policyChangeFrom: oldRecord to: newRecord) == #ordinary
		ifTrue: [ ordinary add: #package ]
		ifFalse: [ changing add: #package ]
]

{ #category : #classifying }
PackageManager class >> policyChangeFrom: anOldPackageOrNil to: aNewPackage [
	"How moving a class from one package record to another classifies (ADR-021 C.4): #ordinary
	when the #temporaries and #classVariables policies are equal, #descriptorChanging otherwise; a
	class of no recorded package is under #immutable policies."
	| oldTemporaries oldClassVariables |
	oldTemporaries := anOldPackageOrNil isNil ifTrue: [ #immutable ] ifFalse: [ anOldPackageOrNil temporaries ].
	oldClassVariables := anOldPackageOrNil isNil ifTrue: [ #immutable ] ifFalse: [ anOldPackageOrNil classVariables ].
	^ (oldTemporaries == aNewPackage temporaries and: [ oldClassVariables == aNewPackage classVariables ])
		ifTrue: [ #ordinary ]
		ifFalse: [ #descriptorChanging ]
]

{ #category : #classifying }
PackageManager >> packageOf: aDefinition explicit: aPackageNameOrNil for: aClass [
	"The package an edit puts the class into: the one given, else the header's #package, else the
	class's own."
	aPackageNameOrNil isNil ifFalse: [ ^ aPackageNameOrNil asSymbol ].
	^ (aDefinition extraAt: #package) ifNil: [ (Behavior packageOf: aClass) ] ifNotNil: [ :name | name asSymbol ]
]

{ #category : #classifying }
PackageManager >> ordered: aCollection [
	"aCollection's properties without repetitions, in classifiedProperties' order."
	^ self class classifiedProperties select: [ :each | aCollection includes: each ]
]

{ #category : #classifying }
PackageManager >> textOf: aKind properties: properties reasons: reasons reason: aReasonOrNil noVersion: aStringOrNil for: aClass [
	"The classification's sentence for the browser; aStringOrNil says why no new version is possible
	(whyNoNewVersionOf:definition:subclasses:kernel:), nil when one is, and aReasonOrNil what keeps
	the change from being made in place."
	aKind == #noChange ifTrue: [ ^ 'the header of ', (Behavior nameOf: aClass), ' changes nothing' ].
	aKind == #ordinary ifTrue: [ ^ 'an ordinary change of ', (Behavior nameOf: aClass), ' (', (self listOf: properties), '): applied in place' ].
	aKind == #refused ifTrue: [ ^ self listOf: reasons ].
	(self class layoutAdviceOf: aClass) isNil ifFalse: [ ^ 'the existing class can''t take this change: ', aReasonOrNil ].
	aReasonOrNil isNil ifFalse: [
		^ 'the existing class can''t take this change: ', aReasonOrNil, '; ', (aStringOrNil ifNil: [ 'a new version applies it' ]) ].
	^ 'a descriptor-changing change of ', (Behavior nameOf: aClass), ' (', (self listOf: properties), '): never applied to the existing class; '
		, (aStringOrNil ifNil: [ 'a new version applies it' ])
]

{ #category : #classifying }
PackageManager >> textOfLayoutChange: changes [
	"The sentence of a change of instance variables in place, with the methods that it concerns."
	| var text |
	text := 'applied in place, to ', changes className asString, ' and to every object of it that exists: ', changes plan.
	changes methods isEmpty ifFalse: [
		text := text, '. The new name comes into ', (VariableChanges textOfMethods: changes methods), ' in the same save' ].
	^ changes users isEmpty ifTrue: [ text ] ifFalse: [ text, '. ', (self textOfUsers: changes users) ]
]

{ #category : #classifying }
PackageManager >> textOfUsers: someUsers [
	"Which methods have to come along and why, each as VariableChanges users has it, and what to do: '2 methods
	use `limit`, which goes: Account>>fee, Savings>>rate. Send each of them corrected in the same save ...'.
	A sentence of its own."
	| gone stuck texts |
	texts := OrderedCollection new.
	gone := someUsers select: [ :each | (each at: 5) isNil ].
	gone isEmpty ifFalse: [
		| names methods |
		names := (gone collect: [ :each | each at: 4 ]) asSet asArray sorted.
		methods := (gone collect: [ :each | VariableChanges textOfMethod: each ]) asSet asArray sorted.
		texts add: methods size printString, (methods size = 1 ifTrue: [ ' method uses ' ] ifFalse: [ ' methods use ' ]), (VariableChanges textOfNames: names), (names size = 1 ifTrue: [ ', which goes: ' ] ifFalse: [ ', which go: ' ]), (self listOf: methods) ].
	stuck := (someUsers reject: [ :each | (each at: 5) isNil ]) collect: [ :each | (VariableChanges textOfMethod: each), ' ', (each at: 5) ].
	stuck isEmpty ifFalse: [
		texts add: stuck size printString, (stuck size = 1 ifTrue: [ ' method' ] ifFalse: [ ' methods' ]), ' can''t get the new name without you: ', (self listOf: stuck asArray sorted) ].
	texts add: 'Send each of them corrected in the same save (methods: { class, side, source, category }), or save it without the variable before, or remove it'.
	^ texts inject: '' into: [ :text :each | text isEmpty ifTrue: [ each ] ifFalse: [ text, '. ', each ] ]
]

{ #category : #classifying }
PackageManager >> withUsers: changes in: aClass to: aDefinition [
	"The VariableChanges changes with the methods that have to come along, since they use a variable which goes
	or can't get a new name by themselves, and with those that get the name into their source. As long as
	nobody has said whether a variable is a new one, it counts as one that goes."
	| users renamed |
	users := self usersOf: changes in: aClass but: #().
	renamed := self renamedMethods: (users reject: [ :each | users anySatisfy: [ :other | (changes removed includes: (other at: 3)) and: [ (other at: 1) == (each at: 1) and: [ (other at: 2) == (each at: 2) ] ] ] ]) by: changes in: aClass to: aDefinition.
	^ changes
		objects: nil
		held: nil
		users: ((users select: [ :each | changes removed includes: (each at: 3) ]) collect: [ :each | self userFor: each why: nil ]) , (renamed at: 2) asArray
		methods: ((renamed at: 1) collect: [ :each | self keyOfMethod: (each at: 2) selector in: (each at: 1) ])
]

{ #category : #classifying }
PackageManager >> userFor: aUser why: aStringOrNil [
	"aUser, a { behavior. selector. name } (usersOf:in:but:), as VariableChanges users has it."
	^ (self keyOfMethod: (aUser at: 2) in: (aUser at: 1)), { aUser at: 3. aStringOrNil }
]

{ #category : #classifying }
PackageManager >> keyOfMethod: aSelector in: aBehavior [
	"{ className. side. selector }."
	^ { (Behavior nameOf: (Behavior instanceSideOf: aBehavior)) asSymbol. (Behavior isMeta: aBehavior) ifTrue: [ #class ] ifFalse: [ #instance ]. aSelector }
]

{ #category : #classifying }
PackageManager >> usersOf: changes in: aClass but: installed [
	"The methods that read or store an own instance variable of aClass which goes or gets another name by
	the VariableChanges changes, but those that installed replaces, each { behavior. selector. name }:
	their sources name a variable that the class has no more. Told by their code
	(Behavior class >> methodsUsingInstanceVariables:of:), for classes bound to their names; a method
	without a source here has none that would be wrong, unless its variable goes."
	| found users |
	found := Behavior methodsUsingInstanceVariables: changes removed, (changes renamed collect: [ :pair | pair at: 1 ]) of: aClass.
	users := OrderedCollection new.
	1 to: found size by: 3 do: [ :index |
		| behavior selector name |
		behavior := found at: index.
		selector := found at: index + 1.
		name := (found at: index + 2) asSymbol.
		((self class isBound: behavior)
			and: [ (installed anySatisfy: [ :each | (each at: 1) == behavior and: [ (each at: 2) selector == selector ] ]) not
			and: [ (changes removed includes: name) or: [ (Behavior methodOf: behavior at: selector) sourceCode notNil ] ] ]) ifTrue: [
				users add: { behavior. selector. name } ] ].
	^ users asArray
]

{ #category : #classifying }
PackageManager >> renamedMethods: someUsers by: changes in: aClass to: aDefinition [
	"{ methods. stuck }: the methods someUsers (usersOf:in:but:) with the new names of their variables in their
	sources, compiled for the class after the change, each { behavior. model. source. category }; and those that
	can't get them by themselves, each as VariableChanges users has it."
	| methods stuck |
	methods := OrderedCollection new.
	stuck := OrderedCollection new.
	someUsers do: [ :user |
		| behavior selector |
		behavior := user at: 1.
		selector := user at: 2.
		(someUsers detect: [ :each | (each at: 1) == behavior and: [ (each at: 2) == selector ] ]) == user ifTrue: [
			| var why method source model |
			method := Behavior methodOf: behavior at: selector.
			source := VariableRenamer rename: method sourceCode names: changes renamed ifImpossible: [ :text | why := text. nil ].
			model := source isNil ifTrue: [ nil ] ifFalse: [ self model: source of: behavior changing: aClass to: aDefinition ].
			(model isKindOf: MethodModel)
				ifTrue: [ methods add: { behavior. model. source. method category isNil ifTrue: [ nil ] ifFalse: [ method category asSymbol ] } ]
				ifFalse: [ stuck add: (self userFor: user why: (why ifNil: [ 'does not compile then: ', model ])) ] ] ].
	^ { methods. stuck }
]

{ #category : #classifying }
PackageManager >> whyNoNewVersionOf: aClass definition: aDefinition subclasses: names kernel: kernel [
	"Why the descriptor-changing header aDefinition gets no new version of aClass (ADR-021 C.5, C.6),
	or nil when it gets one: a class of the kernel packages keeps its definition, a class with
	subclasses gets none (the owner's decision D37, question 12), an abstract value class that
	declares fields is defined in a file alone (C.3), and a new version recompiles the methods from
	sources that an image built with --no-sources does not keep. ADR-021 C.3."
	kernel ifTrue: [ ^ 'no new version of a class of Kernel-*, System or SUnit is made' ].
	names isEmpty ifFalse: [ ^ 'a new version of a class with subclasses is refused (', (self listOf: names), ')' ].
	(aDefinition kind == #abstract and: [ aDefinition fields notEmpty ]) ifTrue: [
		^ 'a running image defines no abstract value class with fields: change its file and build the image again' ].
	(self class hasSourcesOf: aClass) ifTrue: [ ^ nil ].
	^ 'a new version recompiles the methods from their sources, which this image does not keep (manytalk build --no-sources)'
]

{ #category : #classifying }
PackageManager >> newVersionRefusalFor: aClassification definition: aDefinition of: aClass [
	"The refusal of a new version of aClass by aDefinition that the classification does not allow (ADR-021 C.5; D37 question
	12): the classifier's refusal when it refused the header, else refused with why the workflow
	cannot run — the subclasses, which the refusal names as its properties, the kernel, an abstract
	value class with fields, an image without sources —, the classification attached either way."
	aClassification isRefused ifTrue: [ ^ CodeChangeRefusal refusedBy: aClassification ].
	^ CodeChangeRefusal
		tag: #refused
		text: 'no new version of ' , (Behavior nameOf: aClass) , ': ' , (self whyNoNewVersionOf: aClass definition: aDefinition subclasses: aClassification subclasses kernel: (self class isKernelPackage: (Behavior packageOf: aClass)))
		reason: nil
		epoch: nil
		properties: (aClassification subclasses isEmpty ifTrue: [ aClassification properties ] ifFalse: [ aClassification subclasses ])
		classification: aClassification
]

{ #category : #'accessing classes' }
PackageManager >> versionOf: aClass [
	"A request: the class's number among the versions of its name (1 unless I made it a new version); 1 for anything that is no class, told without a message to it (slice WS-MV6)."
	(Behavior isClass: aClass) ifFalse: [ ^ 1 ].
	^ versions at: aClass ifAbsent: [ 1 ]
]

{ #category : #'accessing packages' }
PackageManager >> classNamesInPackage: aSymbol [
	"A request: the sorted names of the classes bound to their names whose package is aSymbol; none for a name that is no text (slice WS-MV6)."
	(self isPlainName: aSymbol) ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	^ ((self classesInPackage: aSymbol) collect: [ :each | (Behavior nameOf: each) asSymbol ]) asArray sorted asReadOnlyCopy
]

{ #category : #'accessing packages' }
PackageManager >> packageNames [
	"A request: the registry's names, sorted, as a read-only Array of Symbols. Sorted once until a package comes or goes: with 245 of them it takes 10 ms, and a save asks several times."
	names isNil ifTrue: [ names := packages keys asArray sorted asReadOnlyCopy ].
	^ names
]

{ #category : #'accessing packages' }
PackageManager >> packageNamed: aSymbol [
	"A request: the record of the package aSymbol names, or nil (nil too for a name that is no text, slice WS-MV6)."
	(self isPlainName: aSymbol) ifFalse: [ ^ nil ].
	^ packages at: aSymbol ifAbsent: [ nil ]
]

{ #category : #'accessing packages' }
PackageManager >> includesPackage: aSymbol [
	"A request: whether the registry holds aSymbol (false for a name that is no text, slice WS-MV6)."
	(self isPlainName: aSymbol) ifFalse: [ ^ false ].
	^ packages includesKey: aSymbol
]

{ #category : #accessing }
PackageManager >> applied [
	"A request: how many changes have been applied."
	^ applied
]

{ #category : #private }
PackageManager >> behaviorNamed: aName side: aSide [
	"The class bound to aName in Smalltalk, or its metaclass for the side #class; nil when the name
	is bound to no class. A method change finds its class as a class change does (boundClassNamed:;
	slice WS-K7): a removed class, every version of a name no class is bound to any more, and a
	class declared at run time and never bound are not found — the change is refused before effect
	as for a missing class (notFound) —, where Smalltalk classNamed:'s walk of the classes found
	them and the change was installed into a class no name reaches (ADR-021 C.5, C.6; the notes of
	slice E8.2, departure 15)."
	| class |
	class := self boundClassNamed: aName.
	class == nil ifTrue: [ ^ nil ].
	^ aSide == #class ifTrue: [ (Behavior classOf: class) ] ifFalse: [ class ]
]

{ #category : #private }
PackageManager >> boundClassNamed: aNameOrNil [
	"The class bound to the name in Smalltalk, or nil: a header's class is the one its name is
	bound to (a former version or a removed class is never the target of a class change)."
	| value |
	aNameOrNil isNil ifTrue: [ ^ nil ].
	value := Smalltalk at: aNameOrNil asSymbol ifAbsent: [ nil ].
	^ (value ~~ nil and: [ (Behavior isClass: value) ]) ifTrue: [ value ] ifFalse: [ nil ]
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
PackageManager >> refused: aString properties: anArray [
	"A refusal by one of my own rules: no reason, the Symbols it concerns."
	^ CodeChangeRefusal tag: #refused text: aString reason: nil properties: anArray
]

{ #category : #private }
PackageManager >> listOf: aCollection [
	"The elements' texts separated by commas."
	^ [ :builder |
		aCollection do: [ :each | builder nextPutAll: each asString ] separatedBy: [ builder nextPutAll: ', ' ].
		builder contents ] value: StringBuilder new
]

{ #category : #private }
PackageManager >> refusalFor: anError concerning: aSelectorOrNil [
	"The refusal for an Error the application of a change signalled: notFound for a KeyNotFound;
	otherwise refused, with the error's class name as the reason, its class and message as the
	text, and aSelectorOrNil — the method whose install or removal was refused — as the property."
	| message text |
	message := anError messageText asString.
	"Slice WS-L1a: description answers the signaller's text too, so a text of the error's own is
	asked of signalerText; an exception whose messageText is its own method keeps the comparison."
	text := (anError signalerText isNil and: [ message = anError description asString ])
		ifTrue: [ message ]
		ifFalse: [ (Behavior nameOf: anError class) asString, ': ', message ].
	(anError isKindOf: KeyNotFound) ifTrue: [ ^ CodeChangeRefusal tag: #notFound text: text ].
	^ CodeChangeRefusal
		tag: #refused
		text: text
		reason: (Behavior nameOf: anError class) asSymbol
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
	"The classes of the image whose package is aName and whose name is bound to them, unsorted: a
	former version or a removed class, still linked, is no class of the package any more (ADR-021
	C.5, C.6). Read from the global table, not the class hierarchy (slice WS-K7): a class bound to
	its name is linked — primBind links and binds in one publication, and the boot's classes are
	linked —, so these are the classes Object withAllSubclasses selected before, without that walk's
	collections, a few a class: 12 s of each package removal under a debug build's collector
	stress. Since slice WS-K76 (the size audit's F7) Smalltalk boundClasses answers the classes
	bound to their names in one pass, where a walk of Smalltalk keys looked each name up — a scan
	of the table each, quadratic in the globals. Neither caller depends on the order:
	classNamesInPackage: sorts the names, a package removal counts the classes."
	| classes |
	classes := OrderedCollection new.
	Smalltalk boundClasses do: [ :each |
		(Behavior packageOf: each) = aName ifTrue: [ classes add: each ] ].
	^ classes
]

{ #category : #private }
PackageManager >> publish: aKind for: aName [
	"Publish the change of the package aName as aKind (ADR-021 C.7) and answer its result; the
	epoch is the code-modification epoch read now, as SystemChange kind:named: reads it."
	^ self publish: aKind for: aName warnings: #()
]

{ #category : #private }
PackageManager >> publish: aKind for: aName warnings: someWarnings [
	"publish:for: with sentences for the result. The one place that announces a package's change: a
	workspace's evaluation may announce through it alone (SystemChangeNotifier announcingMethods)."
	| change |
	change := SystemChangeNotifier notify: (SystemChange kind: aKind package: aName).
	^ CodeChangeResult kind: aKind className: aName side: nil selector: nil category: nil epoch: change epoch warnings: someWarnings
]

{ #category : #private }
PackageManager >> publishClass: aKind of: aClass replacing: anOldClassOrNil since: anEpoch advances: anInteger newMethods: somePairs [
	"Publish the change of the class as aKind — #classDefined, #classChanged or #classVersioned
	(ADR-021 C.7) — and answer its result with D.1's { name, kind, version, epoch }: the epoch read
	after the change, the record's. The record covers the anInteger advances of the code-modification
	epoch my primitives made from anEpoch (slice WS-MV1: the notifier's backstop counts them) and
	names the class — and the version anOldClassOrNil it replaced —, whose methods the registry's
	query lists match (the review of slice WS-MV1, m2), and somePairs, the methods that came with it
	(SystemChange newMethods)."
	| change |
	change := SystemChangeNotifier notify: ((SystemChange kind: aKind ofClass: aClass replacing: anOldClassOrNil since: anEpoch advances: anInteger) withNewMethods: somePairs).
	^ CodeChangeResult kind: aKind className: (Behavior nameOf: aClass) asSymbol classKind: (self class kindOf: aClass) version: (self versionOf: aClass) package: (Behavior packageOf: aClass) epoch: change epoch
]

{ #category : #private }
PackageManager >> publishChangeOf: aClass properties: someSymbols lists: someAspects since: anEpoch warnings: someStrings changes: aVariableChangesOrNil methods: installed [
	"Publish a change of aClass in place, one advance of the epoch from anEpoch, and answer its result.
	The methods that came along, each { behavior. selector. the method it replaced or nil. whether I wrote
	it anew for a variable's new name }, are in the class's one record (SystemChange newMethods), with every
	list that one of them entered or left, so that whoever shows, lists or wrote such a method hears of it as
	of any other save."
	| change aspects pairs |
	aspects := someAspects asSet.
	pairs := installed collect: [ :each |
		| record class var pair |
		record := SystemChange
			installed: (Behavior methodOf: (each at: 1) at: (each at: 2))
			in: (each at: 1)
			selector: (each at: 2)
			replacing: (each at: 3)
			since: anEpoch
			advances: 0.
		(CodeAspect aspectsTouchedBy: record packageOf: [ :category | self packageOfCategory: category ]) do: [ :aspect |
			aspect kind == #method ifFalse: [ aspects add: aspect ] ].
		class := Behavior instanceSideOf: (each at: 1).
		pair := { record side. record selector }.
		((each at: 4) or: [ class ~~ aClass ]) ifTrue: [ pair := pair, { (Behavior nameOf: class) asSymbol } ].
		(each at: 4) ifTrue: [ pair, { #rewritten } ] ifFalse: [ pair ] ].
	change := SystemChangeNotifier notify: ((SystemChange changeOfClass: aClass properties: someSymbols lists: aspects since: anEpoch advances: 1) withNewMethods: pairs asArray).
	^ CodeChangeResult
		kind: #classChanged
		className: (Behavior nameOf: aClass) asSymbol
		classKind: (self class kindOf: aClass)
		version: (self versionOf: aClass)
		package: (Behavior packageOf: aClass)
		epoch: change epoch
		warnings: someStrings
		changes: aVariableChangesOrNil
]

{ #category : #'accessing packages' }
PackageManager >> classesExtendedBy: aPackageName [
	"A request (the class side's comment), answered from the index (starred), not by a walk over the classes."
	| star |
	(aPackageName ~~ nil and: [ SystemChange isPlainText: aPackageName ]) ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	star := '*' , aPackageName asString.
	self validIndex.
	^ (starred keys select: [ :name | (starred at: name) anySatisfy: [ :each | each asString beginsWith: star ] ]) asArray sorted asReadOnlyCopy
]

{ #category : #'accessing packages' }
PackageManager >> packagesOfCategories: someCategories [
	"A request: packageOfCategory: for each."
	^ (someCategories collect: [ :each | self packageOfCategory: each ]) asArray asReadOnlyCopy
]

{ #category : #'accessing packages' }
PackageManager >> methodsNamingPackage: aPackageName [
	"A request: { class. side. selector } of every method of a class bound to its name whose extension category names the package aPackageName."
	^ ((self methodsUnderStarOf: aPackageName where: [ :category | (self packageOfCategory: category) == aPackageName asSymbol ]) collect: [ :each | (each at: 3) asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #'accessing packages' }
PackageManager >> packageOfCategory: aCategoryOrNil [
	"A request: the package that an extension category names, *Package or *Package-protocol, the longest of my registry that fits, or nil (Package class >> nameInCategory:known:)."
	^ Package nameInCategory: aCategoryOrNil known: [ :name | packages includesKey: name asSymbol ]
]

{ #category : #private }
PackageManager >> categoryRefusalFor: aMethodSave in: aPackageNameOrNil [
	"The refusal of a method filed under a star that names no package, or nil, aPackageNameOrNil being its class's: the category alone says to which package a method belongs, and the sources' writer puts one with a star into the files of the package it names, so this one would get into none. Refused before anything is compiled."
	^ (self namesNoPackage: aMethodSave category)
		ifTrue: [ CodeChangeRefusal tag: #refused text: '`' , aMethodSave category asString , '` names no package that the image has (capitals count), and the method would get into no file: ' , (self wordsInsteadOf: aMethodSave category in: aPackageNameOrNil) ]
		ifFalse: [ nil ]
]

{ #category : #private }
PackageManager >> categoryRefusalOfMethods: someTriples forClassNamed: aName in: aPackageNameOrNil [
	"The same of the methods that come with a class's definition, its new version or a change of its header, CodeChange class >> methodTriples:'s: all of them are named, and nothing of the change is made."
	| wrong |
	wrong := someTriples select: [ :each | self namesNoPackage: (each at: 3) ].
	wrong isEmpty ifTrue: [ ^ nil ].
	^ self
		refused: (self listOf: (wrong collect: [ :each |
			(self describe: each selector: nil inClassNamed: (each size = 3 ifTrue: [ aName ] ifFalse: [ each at: 4 ]) asString) , ' in `' , (each at: 3) asString , '`' ]))
			, (wrong size = 1 ifTrue: [ ': the category names' ] ifFalse: [ ': these categories name' ]) , ' no package that the image has (capitals count), and the '
			, (wrong size = 1 ifTrue: [ 'method' ] ifFalse: [ 'methods' ]) , ' would get into no file: ' , (self wordsInsteadOf: (wrong first at: 3) in: aPackageNameOrNil)
		properties: #(#methods)
]

{ #category : #private }
PackageManager >> namesNoPackage: aCategoryOrNil [
	"Whether aCategoryOrNil has a star and no package of my registry behind it."
	^ aCategoryOrNil notNil and: [ (aCategoryOrNil asString beginsWith: '*') and: [ (self packageOfCategory: aCategoryOrNil) isNil ] ]
]

{ #category : #private }
PackageManager >> wordsInsteadOf: aCategory in: aPackageNameOrNil [
	"What to write for aCategory, whose star names no package, on a class of aPackageNameOrNil: the same with the package that there is in other capitals, or else the two ways there are."
	| candidate var package star |
	candidate := Package nameInCategory: aCategory known: [ :name | packages keys anySatisfy: [ :each | each asString sameAs: name ] ].
	candidate isNil ifFalse: [
		package := (packages keys detect: [ :each | each asString sameAs: candidate asString ]) asString.
		^ 'write `' , (Package categoryOf: package insteadOf: aCategory asString known: [ :name | packages includesKey: name asSymbol ]) , '`' ].
	star := 'a star and the name of the package that adds the method, which has to be defined first'.
	^ 'write ' , ((aPackageNameOrNil isNil or: [ self class isKernelPackage: aPackageNameOrNil ])
		ifTrue: [ star ]
		ifFalse: [ 'a protocol without a star for a method of ' , aPackageNameOrNil asString , '''s own, or ' , star ])
]

{ #category : #private }
PackageManager >> methodsUnderStarOf: aPackageName where: aBlock [
	"{ 'Object >> early'. category. { #Object. #instance. #early } } of every method of a class bound to its name whose category begins with the star and aPackageName and for whose category aBlock answers true, by the methods' names. A walk over the methods of the classes that the index says have such categories (starred), and not over the image's: 250,000 methods took 0.6 s."
	| star found classes |
	star := '*' , aPackageName asString.
	found := OrderedCollection new.
	self validIndex.
	classes := OrderedCollection new.
	starred keysAndValuesDo: [ :name :categories |
		(categories anySatisfy: [ :each | each asString beginsWith: star ]) ifTrue: [ (self boundClassNamed: name) ifNotNil: [ :class | classes add: class ] ] ].
	classes do: [ :class |
		{ class. Behavior classOf: class } do: [ :behavior |
			(Behavior methodDictionaryOf: behavior) keysAndValuesDo: [ :selector :method |
				| category |
				category := method category.
				(category notNil and: [ (category asString beginsWith: star) and: [ aBlock value: category asString ] ]) ifTrue: [
					found add: { (Behavior nameOf: behavior) asString , ' >> ' , selector asString. category asString. { (Behavior nameOf: class) asSymbol. (behavior == class ifTrue: [ #instance ] ifFalse: [ #class ]). selector } } ] ] ] ].
	^ (found asArray sorted: [ :a :b | (a at: 1) <= (b at: 1) ])
]

{ #category : #private }
PackageManager >> methodsTakenBy: aName [
	"The methods that a new package aName takes from others, { 'Object >> early'. its category. the category that keeps it where it is } each. A category names the longest name of a package that there is: *Shop-Core-x is Shop's as long as there is no Shop-Core, and lies in Shop's file, and is Shop-Core's from then on, for the image and for the next build, which refuses it in Shop's folder. Only a package whose name begins as aName does, up to a hyphen, can have such methods."
	| known |
	(self packageOfCategory: '*' , aName asString) isNil ifTrue: [ ^ #() ].
	known := [ :each | each = aName asString or: [ packages includesKey: each asSymbol ] ].
	^ ((self methodsUnderStarOf: aName where: [ :category |
		(Package nameInCategory: category known: known) == aName asSymbol and: [ (self packageOfCategory: category) notNil ] ])
		collect: [ :each | { each at: 1. each at: 2. Package categoryOf: (self packageOfCategory: (each at: 2)) asString insteadOf: (each at: 2) known: known } ]) asArray
]

{ #category : #private }
PackageManager >> refusalOf: aName taking: someMethods [
	"The refusal for the page and for Claude: who defines a package has not asked for somebody else's methods, and can save them first."
	| one |
	one := someMethods size = 1.
	^ self
		refused: 'a package ', aName asString, ' would take ', (one ifTrue: [ 'a method' ] ifFalse: [ someMethods size printString, ' methods' ]),
			' from another one, since a category names the longest name of a package that there is. Save first ',
			(self listOf: (someMethods collect: [ :each | (each at: 1), ' under `', (each at: 3), '` instead of `', (each at: 2), '`' ])),
			'. What belongs to ', aName asString, ' gets its category back once the package is there'
		properties: #(#name)
]

{ #category : #private }
PackageManager >> wordsOf: aName taking: someMethods [
	"The same for a program, whose definition goes through."
	| one |
	one := someMethods size = 1.
	^ aName asString, ' takes ', (one ifTrue: [ 'a method' ] ifFalse: [ someMethods size printString, ' methods' ]),
		' from another package, since a category names the longest name of a package that there is: ',
		(self listOf: ((someMethods copyFrom: 1 to: (someMethods size min: 10)) collect: [ :each | (each at: 1), ' in `', (each at: 2), '`, which `', (each at: 3), '` leaves where it is' ])),
		(someMethods size > 10 ifTrue: [ ' and ', (someMethods size - 10) printString, ' more' ] ifFalse: [ '' ]),
		'. ', (one ifTrue: [ 'It stays in its file until a save moves it' ] ifFalse: [ 'They stay in their files until a save moves them' ])
]

{ #category : #private }
PackageManager >> refusalOfLeavingMethods: aName [
	"The refusal of a removal of the package aName that would leave its methods on other packages' classes without a file, or nil: they stand in its folder, which is deleted by hand after the removal, and under its star, which would name another package then, or none."
	| left |
	left := self methodsUnderStarOf: aName where: [ :category | (self packageOfCategory: category) == aName asSymbol ].
	left isEmpty ifTrue: [ ^ nil ].
	^ self
		refused: 'the package ' , aName printString , ' has ' , (left size = 1 ifTrue: [ 'a method' ] ifFalse: [ left size printString , ' methods' ]) , ' on classes of other packages, which would be left without a file: '
			, (self listOf: (left collect: [ :each | (each at: 1) , ' in `' , (each at: 2) , '`' ])) , '. Remove ' , (left size = 1 ifTrue: [ 'it' ] ifFalse: [ 'them' ]) , ' first, or save ' , (left size = 1 ifTrue: [ 'it' ] ifFalse: [ 'them' ]) , ' under another package''s category'
		properties: #(#name)
]

{ #category : #'selector index' }
PackageManager >> implementorsOf: aSymbol [
	"A request (ADR-022 J row 7): the { className. side } pairs of the classes bound to their names
	whose own method dictionary holds aSymbol, from the index made exact first (validIndex), sorted
	by name, the instance side first, read-only."
	| pairs |
	(self isPlainName: aSymbol) ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	self validIndex.
	pairs := OrderedCollection new.
	(instanceImplementors at: aSymbol ifAbsent: [ #() ]) do: [ :name | pairs add: (Array with: name with: #instance) asReadOnlyCopy ].
	(classImplementors at: aSymbol ifAbsent: [ #() ]) do: [ :name | pairs add: (Array with: name with: #class) asReadOnlyCopy ].
	^ self sortedEntries: pairs
]

{ #category : #'selector index' }
PackageManager >> sendersOf: aSymbol [
	"A request (ADR-022 J row 7): the { className. side. selector } triples of the methods whose
	literal frame or a block's holds aSymbol, sorted, read-only — every method the index holds read
	once (literalsOf:include:), the walk bracketed by the epoch and repeated when a modification
	came between, at most walkAttempts times, so that the answer is one moment's."
	| var answer |
	(self isPlainName: aSymbol) ifFalse: [ ^ (Array new: 0) asReadOnlyCopy ].
	answer := (Array new: 0) asReadOnlyCopy.
	1 to: self class walkAttempts do: [ :attempt |
		| epoch triples |
		self validIndex.
		epoch := indexEpoch.
		triples := OrderedCollection new.
		self senders: aSymbol on: #instance in: instanceImplementors into: triples.
		self senders: aSymbol on: #class in: classImplementors into: triples.
		answer := self sortedEntries: triples.
		(epoch notNil and: [ epoch = RuntimeDiagnostics codeModificationEpoch ]) ifTrue: [ ^ answer ] ].
	^ answer
]

{ #category : #'selector index' }
PackageManager >> selectorIndexBuilds [
	"A request: how many walks built the selector index in this session."
	^ indexBuilds
]

{ #category : #'selector index' }
PackageManager >> senders: aSymbol on: aSide in: anIndex into: triples [
	"Add to triples the { className. side. selector } of every method of anIndex — the index of
	aSide — whose literal frame or a block's holds aSymbol; a name or a method that went meanwhile
	is passed over (the walk's epoch tells)."
	anIndex keysAndValuesDo: [ :selector :names |
		names do: [ :name |
			| behavior method |
			behavior := self behaviorNamed: name side: aSide.
			method := behavior == nil ifTrue: [ nil ] ifFalse: [ Behavior methodOf: behavior at: selector ].
			(method notNil and: [ self literalsOf: method include: aSymbol ]) ifTrue: [
				triples add: (Array with: name with: aSide with: selector) asReadOnlyCopy ] ] ]
]

{ #category : #'selector index' }
PackageManager >> literalsOf: aCompiledCode include: aSymbol [
	"Whether the literal frame of aCompiledCode — a CompiledMethod or a CompiledBlock —, or of one
	of its blocks, nested ones included, holds aSymbol (CompiledMethod >> literals, a fresh copy of
	the frame, ADR-021 B.2: immediates, values, binding objects, the CompiledBlocks, LiteralArrays,
	which are data and not looked into)."
	aCompiledCode literals do: [ :each |
		each == aSymbol ifTrue: [ ^ true ].
		(each class == CompiledBlock and: [ self literalsOf: each include: aSymbol ]) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #'selector index' }
PackageManager >> sortedEntries: aCollection [
	"The index's entries — { className. side } pairs or { className. side. selector } triples — as
	a read-only Array sorted by name, the instance side first, then by selector."
	^ (aCollection asArray sorted: [ :a :b | self entry: a precedes: b ]) asReadOnlyCopy
]

{ #category : #'selector index' }
PackageManager >> entry: anEntry precedes: anotherEntry [
	| name other |
	name := (anEntry at: 1) asString.
	other := (anotherEntry at: 1) asString.
	name = other ifFalse: [ ^ name < other ].
	(anEntry at: 2) == (anotherEntry at: 2) ifFalse: [ ^ (anEntry at: 2) == #instance ].
	anEntry size < 3 ifTrue: [ ^ true ].
	^ (anEntry at: 3) asString <= (anotherEntry at: 3) asString
]

{ #category : #'selector index' }
PackageManager >> validIndex [
	"Make the selector index exact now: kept when its epoch is the code-modification epoch — no
	modification since it was last exact —, built again by a walk otherwise (buildIndex)."
	(indexEpoch notNil and: [ indexEpoch = RuntimeDiagnostics codeModificationEpoch ]) ifTrue: [ ^ self ].
	self buildIndex
]

{ #category : #'selector index' }
PackageManager >> buildIndex [
	"Build the selector index by a walk of the classes bound to their names — the global table, as
	classesInPackage: reads it, a name's value that is a class of that name —, entering each side's
	own selectors under the name. The walk is bracketed by the code-modification epoch: the index is
	exact at that epoch when it did not move meanwhile; otherwise the walk is repeated, at most
	walkAttempts times, and the last leaves the index without an epoch, to be built again by the next
	query. Since slice WS-K76 (the size audit's F7) the classes come from Smalltalk boundClasses,
	one pass over the table, where a walk of Smalltalk keys looked each name up: the build is linear
	in the classes and their selectors. So are the lists of a selector's classes: each is gathered in a
	collection that grows, and made the Array that the index keeps at the end. With a copy for each class
	that was entered, a selector of 20,000 classes took minutes."
	1 to: self class walkAttempts do: [ :attempt |
		| before |
		before := RuntimeDiagnostics codeModificationEpoch.
		instanceImplementors := IdentityDictionary new.
		classImplementors := IdentityDictionary new.
		starred := IdentityDictionary new.
		Smalltalk boundClasses do: [ :each | self gatherClass: each ].
		{ instanceImplementors. classImplementors } do: [ :index |
			index keys do: [ :selector | index at: selector put: (index at: selector) asArray ] ].
		indexBuilds := indexBuilds + 1.
		before = RuntimeDiagnostics codeModificationEpoch ifTrue: [ ^ indexEpoch := before ] ].
	indexEpoch := nil
]

{ #category : #'selector index' }
PackageManager >> gatherClass: aClass [
	"enterClass: while the index is built, when each class comes once and no list has to be looked through."
	| name |
	name := (Behavior nameOf: aClass) asSymbol.
	{ { aClass. instanceImplementors }. { Behavior classOf: aClass. classImplementors } } do: [ :side |
		| index |
		index := side at: 2.
		(Behavior methodDictionaryOf: (side at: 1)) keysAndValuesDo: [ :selector :method |
			| names |
			names := index at: selector ifAbsent: [ nil ].
			names isNil ifTrue: [ index at: selector put: (OrderedCollection with: name) ] ifFalse: [ names add: name ].
			self star: name category: method category ] ]
]

{ #category : #'selector index' }
PackageManager >> index: aBlock afterAdvancing: anInteger from: anEpoch [
	"Maintain the selector index after a change of mine whose primitives advanced the
	code-modification epoch anInteger times from anEpoch, read before the first of them (§28.3: an
	installation, a removal, a definition, a binding, an update each advance it once). When the
	index was exact at anEpoch and the epoch is now exactly anInteger later — no other writer's
	modification came between —, aBlock enters the change and the index is exact at the epoch now;
	otherwise it keeps its old epoch, and the next query builds it again (validIndex). Nothing
	before the first query. Since the review of slice WS-K46 this form says nothing of the retired
	index, so it leaves that index stale, to be built again by the next listing: a change that
	unbound a class through it would otherwise leave the class neither live nor retired. Every
	change of mine says what it retired instead, nil for nothing
	(index:retiring:afterAdvancing:from:)."
	retiredEpoch := nil.
	^ self index: aBlock retiring: nil afterAdvancing: anInteger from: anEpoch
]

{ #category : #'selector index' }
PackageManager >> index: aBlock retiring: aClassOrNil afterAdvancing: anInteger from: anEpoch [
	"index:afterAdvancing:from: for a change that retired aClassOrNil — a removal's class, the
	version a new one replaced —, or nil for a change that retired none (a method saved or removed,
	a header changed in place): the retired index is maintained first
	(retiring:afterAdvancing:from:; slice WS-K46), then the selector index."
	| now |
	self retiring: aClassOrNil afterAdvancing: anInteger from: anEpoch.
	indexEpoch isNil ifTrue: [ ^ self ].
	now := RuntimeDiagnostics codeModificationEpoch.
	(indexEpoch = anEpoch and: [ now = (anEpoch + anInteger) ]) ifFalse: [ ^ self ].
	aBlock value.
	indexEpoch := now
]

{ #category : #'selector index' }
PackageManager >> indexOfSide: aSide [
	"The index of the class's own selectors (#instance) or of its metaclass's (#class)."
	^ aSide == #class ifTrue: [ classImplementors ] ifFalse: [ instanceImplementors ]
]

{ #category : #'selector index' }
PackageManager >> enterClass: aClass [
	"Enter the selectors of aClass and of its metaclass under the class's name (their method
	dictionaries' snapshots, Behavior >> methodDictionary)."
	| name |
	name := (Behavior nameOf: aClass) asSymbol.
	(Behavior methodDictionaryOf: aClass) keysAndValuesDo: [ :each :method | self enter: name under: each in: instanceImplementors; star: name category: method category ].
	(Behavior methodDictionaryOf: (Behavior classOf: aClass)) keysAndValuesDo: [ :each :method | self enter: name under: each in: classImplementors; star: name category: method category ]
]

{ #category : #'selector index' }
PackageManager >> star: aName category: aCategoryOrNil [
	"Note that the class aName has a method in aCategoryOrNil, if that is an extension category: the index of them, class name -> its extension categories. One that its last method has left stays noted until the class is withdrawn or the index built again; whoever asks reads the methods of the classes that it finds here."
	| text noted |
	aCategoryOrNil == nil ifTrue: [ ^ self ].
	text := aCategoryOrNil asString.
	(text notEmpty and: [ text first = $* ]) ifFalse: [ ^ self ].
	noted := starred at: aName ifAbsent: [ nil ].
	noted isNil ifTrue: [ ^ starred at: aName put: { aCategoryOrNil } ].
	(noted includes: aCategoryOrNil) ifFalse: [ starred at: aName put: (noted copyWith: aCategoryOrNil) ]
]

{ #category : #'selector index' }
PackageManager >> withdrawClass: aClass [
	"Take the class's name out from under the selectors of aClass and of its metaclass: a removed
	class, a version a new one replaced."
	| name |
	name := (Behavior nameOf: aClass) asSymbol.
	(Behavior methodDictionaryOf: aClass) keysDo: [ :each | self withdraw: name under: each in: instanceImplementors ].
	(Behavior methodDictionaryOf: (Behavior classOf: aClass)) keysDo: [ :each | self withdraw: name under: each in: classImplementors ].
	starred removeKey: name ifAbsent: [ nil ]
]

{ #category : #'selector index' }
PackageManager >> enter: aName under: aSelector in: anIndex [
	"Enter aName under aSelector: the names of a selector are an Array, most of them of one name,
	which a walk reads faster than a set (sendersOf:)."
	| names |
	names := anIndex at: aSelector ifAbsent: [ nil ].
	names isNil ifTrue: [ ^ anIndex at: aSelector put: (Array with: aName) ].
	(names includes: aName) ifFalse: [ anIndex at: aSelector put: (names copyWith: aName) ]
]

{ #category : #'selector index' }
PackageManager >> withdraw: aName under: aSelector in: anIndex [
	"Take aName out from under aSelector; a selector no name defines any more leaves the index."
	| names rest |
	names := anIndex at: aSelector ifAbsent: [ ^ self ].
	rest := names reject: [ :each | each == aName ].
	rest isEmpty ifTrue: [ ^ anIndex removeKey: aSelector ].
	anIndex at: aSelector put: rest
]

{ #category : #'retired index' }
PackageManager >> classesOfPackage: aSymbolOrNil [
	"A request (slice WS-K46; ADR-021 C.5, C.6): { held. live. retired } of the package aSymbolOrNil
	names, nil the classes declared at run time without one (the class side's comment) — the live
	classes from the global table (classesInPackage:), each with its version, the retired versions'
	rows from the retired index made exact first (validRetiredIndex), copied, never read again:
	however many retired versions the package has, no class but a live one is visited. Nothing for
	a name that is no text."
	| name live |
	(aSymbolOrNil == nil or: [ self isPlainName: aSymbolOrNil ]) ifFalse: [ ^ { false. (Array new: 0) asReadOnlyCopy. (Array new: 0) asReadOnlyCopy } asReadOnlyCopy ].
	name := aSymbolOrNil == nil ifTrue: [ nil ] ifFalse: [ aSymbolOrNil asSymbol ].
	self validRetiredIndex.
	live := (self classesInPackage: name) collect: [ :each | { each. self versionOf: each } asReadOnlyCopy ].
	^ {
		name ~~ nil and: [ packages includesKey: name ].
		live asArray asReadOnlyCopy.
		self rowsOfPackage: name } asReadOnlyCopy
]

{ #category : #'retired index' }
PackageManager >> packageCensus [
	"A request (slice WS-K46): { package. live. retired. held } of every package a class bound to its
	name names, the retired index names or the registry holds (the class side's comment) — one walk
	of the global table, as classesInPackage: makes it, the retired versions counted from the index
	made exact first, the registry's packages without a class with nothing."
	| live names |
	self validRetiredIndex.
	live := IdentityDictionary new.
	Smalltalk boundClasses do: [ :each |
		| package |
		package := Behavior packageOf: each.
		live at: package put: (live at: package ifAbsent: [ 0 ]) + 1 ].
	"The names as an IdentityDictionary's keys, which may be nil — the classes without a package —,
	where a set's element may not."
	names := IdentityDictionary new.
	live keysDo: [ :each | names at: each put: true ].
	retired keysDo: [ :each | names at: each put: true ].
	packages keysDo: [ :each | names at: each put: true ].
	^ (names keys asArray collect: [ :each |
		{ each. live at: each ifAbsent: [ 0 ]. (retired at: each ifAbsent: [ #() ]) size. each ~~ nil and: [ packages includesKey: each ] } asReadOnlyCopy ]) asReadOnlyCopy
]

{ #category : #'retired index' }
PackageManager >> retiredIndexBuilds [
	"A request: how many walks built the retired index in this session."
	^ retiredBuilds
]

{ #category : #'retired index' }
PackageManager >> retiredRowsRead [
	"A request: how many retired classes' rows I read in this session (retiredRowOf:)."
	^ retiredReads
]

{ #category : #'retired index' }
PackageManager >> validRetiredIndex [
	"Make the retired index exact now: kept when its epoch is the code-modification epoch — no
	modification since it was last exact —, built again by a walk otherwise (buildRetiredIndex)."
	(retiredEpoch ~~ nil and: [ retiredEpoch = RuntimeDiagnostics codeModificationEpoch ]) ifTrue: [ ^ self ].
	self buildRetiredIndex
]

{ #category : #'retired index' }
PackageManager >> buildRetiredIndex [
	"Build the retired index by a walk of the linked classes — Object and, depth first, its
	subclasses, as ToolSession >> linkedClasses walks them —, entering every class whose name is not
	bound to it (C.5's rule as written, isRetired:): a version a new one replaced, a removed class,
	a class declared at run time and never bound. The walk is bracketed by the code-modification
	epoch, as the selector index's is (buildIndex): repeated when the epoch moved, at most
	walkAttempts times, the last leaving the index without an epoch, to be built again by the next
	query. The only walk that visits a retired version: once a session, and once after every
	modification I did not make or could not account for."
	| absent |
	absent := [ nil ].
	1 to: self class walkAttempts do: [ :attempt |
		| before |
		before := RuntimeDiagnostics codeModificationEpoch.
		retired := IdentityDictionary new.
		self enterRetiredFrom: Object absent: absent.
		retiredBuilds := retiredBuilds + 1.
		before = RuntimeDiagnostics codeModificationEpoch ifTrue: [ ^ retiredEpoch := before ] ].
	retiredEpoch := nil
]

{ #category : #'retired index' }
PackageManager >> enterRetiredFrom: aClass absent: aBlock [
	"Enter aClass when its name is not bound to it — the class itself, read into its row at its
	package's first listing (rowsOfPackage:) —, then, depth first, its subclasses; the loop is
	inlined and aBlock, answering nil, made once for the whole walk."
	| subclasses |
	(Smalltalk at: (Behavior nameOf: aClass) asSymbol ifAbsent: aBlock) == aClass ifFalse: [ (self retiredOfPackage: (Behavior packageOf: aClass)) add: aClass ].
	subclasses := Behavior subclassesOf: aClass.
	1 to: subclasses size do: [ :index | self enterRetiredFrom: (subclasses at: index) absent: aBlock ]
]

{ #category : #'retired index' }
PackageManager >> retire: aClass [
	"Enter the retired class aClass under its package (nil for none), its row read now
	(retiredRowOf:): a removal's class, the version a new one replaced."
	(self retiredOfPackage: (Behavior packageOf: aClass)) add: (self retiredRowOf: aClass)
]

{ #category : #'retired index' }
PackageManager >> retiredOfPackage: aSymbolOrNil [
	"The retired index's collection of the package aSymbolOrNil, made when it has none."
	| var rows |
	rows := retired at: aSymbolOrNil ifAbsent: [ nil ].
	rows == nil ifTrue: [ rows := retired at: aSymbolOrNil put: OrderedCollection new ].
	^ rows
]

{ #category : #'retired index' }
PackageManager >> rowsOfPackage: aSymbolOrNil [
	"The retired versions' rows of the package aSymbolOrNil, a read-only Array: a class the walk
	entered (buildRetiredIndex) is read into its row here, at the first listing of its package
	after the walk, and kept so, so that a walk reads no more of a class than whether its name is
	bound to it and its package, and a row is read once whichever way its class came in."
	| rows |
	rows := retired at: aSymbolOrNil ifAbsent: [ ^ (Array new: 0) asReadOnlyCopy ].
	1 to: rows size do: [ :index |
		(Behavior isClass: (rows at: index)) ifTrue: [ rows at: index put: (self retiredRowOf: (rows at: index)) ] ].
	^ rows asArray asReadOnlyCopy
]

{ #category : #'retired index' }
PackageManager >> retiredRowOf: aClass [
	"The retired class's row (PackageManager class >> retiredRowOf:version:) with its version,
	counted (retiredRowsRead; the review of slice WS-K46)."
	retiredReads := retiredReads + 1.
	^ self class retiredRowOf: aClass version: (self versionOf: aClass)
]

{ #category : #'retired index' }
PackageManager >> retiring: aClassOrNil afterAdvancing: anInteger from: anEpoch [
	"Maintain the retired index after a change of mine whose primitives advanced the
	code-modification epoch anInteger times from anEpoch, as index:afterAdvancing:from: maintains the
	selector index: when the index was exact at anEpoch and the epoch is now exactly anInteger later,
	aClassOrNil — the class a removal unbound, the version a new one replaced — is entered (none for
	a change that retires nothing) and the index is exact at the epoch now; otherwise it keeps its
	old epoch, and the next query builds it again (validRetiredIndex). Nothing before the first
	query."
	| now |
	retiredEpoch == nil ifTrue: [ ^ self ].
	now := RuntimeDiagnostics codeModificationEpoch.
	(retiredEpoch = anEpoch and: [ now = (anEpoch + anInteger) ]) ifFalse: [ ^ self ].
	aClassOrNil == nil ifFalse: [ self retire: aClassOrNil ].
	retiredEpoch := now
]

{ #category : #printing }
PackageManager >> printOn: aStream [
	aStream nextPutAll: 'a PackageManager('; print: packages size; nextPutAll: ' packages, '; print: applied; nextPutAll: ' applied)'
]
