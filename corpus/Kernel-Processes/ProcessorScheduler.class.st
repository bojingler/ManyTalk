"I am the class of the global Processor, the application-visible face of the scheduler
(spec §27). Processor activeProcess answers the Process owning the current logical execution
(§5.2); yield is a scheduling safe point and a cancellation point (§8.2). Everything that
schedules, parks or helps is runtime machinery behind the primitives; diagnostics about physical
workers belong to RuntimeDiagnostics (§31), not here."
Class {
	#name : #ProcessorScheduler,
	#superclass : #IdentityObject,
	#category : 'Kernel-Processes'
}

{ #category : #accessing }
ProcessorScheduler >> activeProcess [
	"The Process executing the current logical execution; stable across migration and
	helping (§5.3), and the invoking process inside a safe callable (§6.9.5)."
	<primitive: #activeProcess>
	self primitiveFailed
]

{ #category : #scheduling }
ProcessorScheduler >> yield [
	"Give other runnable processes a chance to run; a cancellation point. With one process it
	returns immediately."
	<primitive: #processYield>
	self primitiveFailed
]

{ #category : #printing }
ProcessorScheduler >> printOn: aStream [
	aStream nextPutAll: 'Processor'
]
