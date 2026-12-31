"I am the Smalltalk form of mt_sched::schedule::ScheduleScript (ADR-011 A.1; docs/maintain/conformance.md
'Scripted-interleaving harness'): the checkpoints a scenario passes through and the
happens-before constraints a test wants between them, installed runtime-wide for the dynamic
extent of the scenario. Build me with named:, declare checkpoints with checkpoint:, checkpoint:in:
(pinning the frame context — the selector of the method, 'Method selector' or 'Block' — the
checkpoint must be reached in; a mismatch fails the run), checkpoint:for: (binding the name to a
process role: only the process whose name is the role is constrained, every other process passes
the name unconstrained), checkpoint:for:occurrence: (binding the n-th arrival of the role at the
name — of any process when the role is nil —, so that the role's other arrivals there pass
unconstrained; ADR-018 I), and orders with order:before:, sequence: (declaring the names not yet
declared and ordering them consecutively) and thread:sequence: (the program order of one role,
declared with that role, so that an impossible order against it is a cycle at validation rather
than a deadlock at run time).

A plain role binding is consumed by the role's first arrival, and a second process of the role
arriving at the name fails the run (InvalidSchedule, 'already reached'). That suits a role one
process plays; every turn of an actor, however, runs under the actor's name, and the invocations
of a parallel collection have no name. An occurrence-qualified binding counts the role's arrivals
at the name since the install and constrains only the n-th: 'the third turn of A at
#actorTurnStarted' is checkpoint: #actorTurnStarted for: 'A' occurrence: 3, 'the second callback
to start' checkpoint: #callbackStarted for: nil occurrence: 2. A process held there and released
re-arrives without being counted again; once it has passed, its own later arrivals are new ones.
A name is still declared once, with at most one occurrence.

install validates — unknown, duplicate and self-ordered names and cycles fail with InvalidSchedule
before anything runs — and installs the script; while one is installed a second install fails.
uninstall removes it, waking every holder, and answers whether every checkpoint was arrived at;
ScheduleScript class >> installedSerial tells which one is installed, by its serial number (nil
for none), isInstalled whether one is, and uninstallInstalled removes whichever is; install
records its serial and the installer bound in its process (installer:during:, a DynamicBinding
inherited by the children a process creates), so that isInstalledBy: tells TestRunner's hygiene
a script its test installed (slice WS-MC2, ADR-035 E.3). InstalledSerial and InstalledBy are var
class variables whose one writer is install (and the class-side initialize); Installer is a
sealed constant.
isComplete and remaining read the installed script's progress (ScheduleScript class >> status
answers { isComplete. remaining. trace }, the trace being the names passed since the install, in
pass order; RuntimeDiagnostics checkpointTrace exposes it). One test method per scripted order:
TestCase >> runSchedule:during: installs, runs, asserts completeness and uninstalls on every
exit. Both executors honour an installed script."
Class {
	#name : #ScheduleScript,
	#superclass : #IdentityObject,
	#instVars : [ 'name', 'checkpoints', 'orders' ],
	#classVars : [ 'Installer', 'var InstalledSerial', 'var InstalledBy' ],
	#category : 'System'
}

{ #category : #'class initialization' }
ScheduleScript class >> initialize [
	"Boot phase (ADR-014 §1): the installer's DynamicBinding, unbound (nil) outside a test runner's extent, and no install recorded."
	Installer := DynamicBinding default: nil.
	InstalledSerial := nil.
	InstalledBy := nil
]

{ #category : #installers }
ScheduleScript class >> installer: aToken during: aBlock [
	"Evaluate aBlock with aToken — a String or an Integer, a value — as the installer of every script this process and the children it creates meanwhile install (slice WS-MC2; ADR-035 E.3): how TestRunner knows a script its test installed."
	Installer isNil ifTrue: [ ^ aBlock value ].
	^ Installer value: aToken during: aBlock
]

{ #category : #installers }
ScheduleScript class >> isInstalledBy: aToken [
	"Whether the script installed now was installed by an install under installer: aToken during: — the install this class recorded is the installed one, by its serial number, and its installer is aToken."
	| serial |
	aToken isNil ifTrue: [ ^ false ].
	serial := self installedSerial.
	^ serial notNil and: [ serial = InstalledSerial and: [ InstalledBy = aToken ] ]
]

{ #category : #'instance creation' }
ScheduleScript class >> named: aSymbol [
	^ self new setName: aSymbol
]

{ #category : #status }
ScheduleScript class >> status [
	"{ isComplete. remaining. trace }: whether every declared checkpoint of the installed script
	has been arrived at (true without a script), the declared names not yet arrived at, and the
	names passed since the install (or the last clear), in pass order."
	<primitive: #scheduleStatus>
	self primitiveFailed
]

{ #category : #status }
ScheduleScript class >> isInstalled [
	"Whether a script is installed runtime-wide (slice WS-MC2; ADR-035 E.3)."
	^ self installedSerial notNil
]

{ #category : #status }
ScheduleScript class >> installedSerial [
	"The installed script's serial number — every install counts one more from 1 —, or nil without a script (slice WS-MC2; ADR-035 E.3): which script is installed, by identity."
	<primitive: #scheduleInstalled>
	self primitiveFailed
]

{ #category : #installing }
ScheduleScript class >> uninstallInstalled [
	"Remove the installed script, whichever it is, waking every holder; answers whether it was
	complete (nil when none was installed): uninstall without the script's object, for a runner
	that finds a script a test left installed (slice WS-MC2; ADR-035 E.3, as manytalk test does
	between tests)."
	<primitive: #scheduleUninstall>
	self primitiveFailed
]

{ #category : #status }
ScheduleScript class >> checkpointTrace [
	"The names passed since the install (or the last clear), in pass order."
	^ self status at: 3
]

{ #category : #initialization }
ScheduleScript >> initialize [
	checkpoints := OrderedCollection new.
	orders := OrderedCollection new
]

{ #category : #initialization }
ScheduleScript >> setName: aSymbol [
	name := aSymbol
]

{ #category : #accessing }
ScheduleScript >> name [
	^ name
]

{ #category : #declaring }
ScheduleScript >> checkpoint: aSymbol [
	self checkpoint: aSymbol in: nil for: nil
]

{ #category : #declaring }
ScheduleScript >> checkpoint: aSymbol in: aContextString [
	"Declare aSymbol pinned to the frame context aContextString (a selector, 'Method
	selector' or 'Block'); reaching it elsewhere fails the run."
	self checkpoint: aSymbol in: aContextString for: nil
]

{ #category : #declaring }
ScheduleScript >> checkpoint: aSymbol for: aRole [
	"Declare aSymbol for the process whose name is aRole; other processes pass it
	unconstrained (ADR-011 A.1 rule 1)."
	self checkpoint: aSymbol in: nil for: aRole
]

{ #category : #declaring }
ScheduleScript >> checkpoint: aSymbol for: aRoleOrNil occurrence: anInteger [
	"Declare aSymbol for the anInteger-th arrival there of a process whose name is aRoleOrNil —
	of any process when aRoleOrNil is nil — since the install; the role's other arrivals pass
	unconstrained (ADR-018 I): checkpoint: #actorTurnStarted for: 'A' occurrence: 3 binds the
	third turn of the actor named A. InvalidArgument unless anInteger is a positive integer."
	self checkpoint: aSymbol in: nil for: aRoleOrNil occurrence: anInteger
]

{ #category : #declaring }
ScheduleScript >> checkpoint: aSymbol in: aContextOrNil for: aRoleOrNil [
	self checkpoint: aSymbol in: aContextOrNil for: aRoleOrNil occurrence: nil
]

{ #category : #declaring }
ScheduleScript >> checkpoint: aSymbol in: aContextOrNil for: aRoleOrNil occurrence: anIntegerOrNil [
	"The general declaration: a frame context, a role and an occurrence, each optional (nil)."
	(anIntegerOrNil isNil or: [ anIntegerOrNil isInteger and: [ anIntegerOrNil > 0 ] ])
		ifFalse: [ ^ InvalidArgument signal: 'an occurrence is a positive integer, not ', anIntegerOrNil printString ].
	checkpoints add: { aSymbol. aContextOrNil. aRoleOrNil. anIntegerOrNil }
]

{ #category : #declaring }
ScheduleScript >> order: firstSymbol before: thenSymbol [
	orders add: { firstSymbol. thenSymbol }
]

{ #category : #declaring }
ScheduleScript >> sequence: anArray [
	"Declare the names of anArray not yet declared and order them consecutively."
	anArray do: [ :each | (self declares: each) ifFalse: [ self checkpoint: each ] ].
	self orderConsecutive: anArray
]

{ #category : #declaring }
ScheduleScript >> thread: aRole sequence: anArray [
	"The program order of one role (ADR-011 A.1 rule 2): declare the names of anArray not yet
	declared for aRole and order them consecutively."
	anArray do: [ :each | (self declares: each) ifFalse: [ self checkpoint: each for: aRole ] ].
	self orderConsecutive: anArray
]

{ #category : #private }
ScheduleScript >> declares: aSymbol [
	^ (checkpoints detect: [ :each | (each at: 1) == aSymbol ] ifNone: [ nil ]) notNil
]

{ #category : #private }
ScheduleScript >> orderConsecutive: anArray [
	1 to: anArray size - 1 do: [ :i | self order: (anArray at: i) before: (anArray at: i + 1) ]
]

{ #category : #installing }
ScheduleScript >> install [
	"Validate and install the receiver runtime-wide; InvalidSchedule when the script cannot
	run or another script is installed. The install's serial number and the installer bound in
	this process (installer:during:) are recorded, so that a test runner knows a script its test
	installed (slice WS-MC2)."
	| installed |
	installed := self primInstall: name checkpoints: checkpoints asArray orders: orders asArray.
	InstalledSerial := self class installedSerial.
	InstalledBy := Installer isNil ifTrue: [ nil ] ifFalse: [ Installer value ].
	^ installed
]

{ #category : #installing }
ScheduleScript >> primInstall: aName checkpoints: checkpointArray orders: orderArray [
	"checkpointArray holds { name. contextOrNil. roleOrNil. occurrenceOrNil } entries,
	orderArray { first. then } pairs. The primitive signals InvalidSchedule itself with the
	validation message."
	<primitive: #scheduleInstall>
	^ InvalidSchedule signal: 'the schedule script could not be installed'
]

{ #category : #installing }
ScheduleScript >> uninstall [
	"Remove the installed script, waking every holder; answers whether it was complete (nil
	when none was installed)."
	<primitive: #scheduleUninstall>
	self primitiveFailed
]

{ #category : #status }
ScheduleScript >> isComplete [
	^ self class status at: 1
]

{ #category : #status }
ScheduleScript >> remaining [
	^ self class status at: 2
]

{ #category : #printing }
ScheduleScript >> printOn: aStream [
	aStream nextPutAll: 'a ScheduleScript('; nextPutAll: name printString; nextPut: $)
]
