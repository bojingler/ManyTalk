"I am the schedule-injection hook of ADR-003 and ADR-011 A.1 (spec §34.3 stage 2, the scripted
interleavings; both executors honour an installed script, ADR-011 A.2). Checkpoint reach: #name is arrive-and-hold: the arrival
is recorded at once and the process then holds — a managed wait, and so a cancellation point
when unmasked (§8.2) — while a declared predecessor of the name has not been arrived at; every
arrival wakes the held processes whose predecessors are complete. A name no installed
ScheduleScript declares is unconstrained: a no-op in parallel mode and a seeded decision point in
reference mode, where the scheduler may let another runnable process run first, so production
code may carry checkpoints that only some tests constrain. A name bound to a role
(ScheduleScript checkpoint:for:) constrains only the process whose name (Process name:) is that
role. A second process arriving at a consumed name is the script error InvalidSchedule.

Checkpoint await: #name parks until the name has been arrived at by anyone since the script was
installed (or the trace cleared) and records nothing: this is how a test waits for a
runtime-internal checkpoint (#childAccepted, #awaitOutcomeParked, ...) before acting. I have no
instances; both messages are class-side primitives (checkpointReach, checkpointAwait) with the
suspension effect."
Class {
	#name : #Checkpoint,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #'instance creation' }
Checkpoint class >> new [
	^ self shouldNotImplement
]

{ #category : #reaching }
Checkpoint class >> reach: aSymbol [
	"Arrive at aSymbol and hold while a declared predecessor is pending (ADR-011 A.1);
	unconstrained when no installed script declares aSymbol for this process."
	<primitive: #checkpointReach>
	self primitiveFailed
]

{ #category : #reaching }
Checkpoint class >> await: aSymbol [
	"Park until aSymbol has been arrived at by any process; record nothing."
	<primitive: #checkpointAwait>
	self primitiveFailed
]
