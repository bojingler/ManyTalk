"I am the Smalltalk form of mt_sched::schedule::ScheduleScript (ADR-011 A.1; docs/conformance.md
'Scripted-interleaving harness'): the checkpoints a scenario passes through and the
happens-before constraints a test wants between them, installed runtime-wide for the dynamic
extent of the scenario. Build me with named:, declare checkpoints with checkpoint:, checkpoint:in:
(pinning the frame context — the selector of the method, 'Method selector' or 'Block' — the
checkpoint must be reached in; a mismatch fails the run), checkpoint:for: (binding the name to a
process role: only the process whose name is the role is constrained, every other process passes
the name unconstrained), and orders with order:before:, sequence: (declaring the names not yet
declared and ordering them consecutively) and thread:sequence: (the program order of one role,
declared with that role, so that an impossible order against it is a cycle at validation rather
than a deadlock at run time).

install validates — unknown, duplicate and self-ordered names and cycles fail with InvalidSchedule
before anything runs — and installs the script; while one is installed a second install fails.
uninstall removes it, waking every holder, and answers whether every checkpoint was arrived at.
isComplete and remaining read the installed script's progress (ScheduleScript class >> status
answers { isComplete. remaining. trace }, the trace being the names passed since the install, in
pass order; RuntimeDiagnostics checkpointTrace exposes it). One test method per scripted order:
TestCase >> runSchedule:during: installs, runs, asserts completeness and uninstalls on every
exit. Both executors honour an installed script."
Class {
	#name : #ScheduleScript,
	#superclass : #IdentityObject,
	#instVars : [ 'name', 'checkpoints', 'orders' ],
	#category : 'System'
}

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
ScheduleScript >> checkpoint: aSymbol in: aContextOrNil for: aRoleOrNil [
	checkpoints add: { aSymbol. aContextOrNil. aRoleOrNil }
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
	run or another script is installed."
	^ self primInstall: name checkpoints: checkpoints asArray orders: orders asArray
]

{ #category : #installing }
ScheduleScript >> primInstall: aName checkpoints: checkpointArray orders: orderArray [
	"checkpointArray holds { name. contextOrNil. roleOrNil } triples, orderArray { first. then }
	pairs. The primitive signals InvalidSchedule itself with the validation message."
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
