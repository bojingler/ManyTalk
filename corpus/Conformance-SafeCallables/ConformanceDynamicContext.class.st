"Fixture: a DynamicBinding reachable through a global (this class), never through a capture: a
safe callable may not capture process-owned mutable storage, but global access is ordinary
shared managed-memory access (§6.9.8). The binding is created at boot by the class-side
initialize (ADR-009 P1: class-side state lives in shared storage, so a process-owned object
created lazily at run time would be rejected with BoundaryViolation, ADR-011 E.3) and defaults
to #unbound; SafeCallableTest rebinds it with value:during: around an invocation to show that
the invocation sees the invoking process's dynamic bindings (§6.9.5, F-34.3-151). I have no
instances."
Class {
	#name : #ConformanceDynamicContext,
	#superclass : #IdentityObject,
	#classVars : [ 'Current' ],
	#category : 'Conformance-SafeCallables'
}

{ #category : #'class initialization' }
ConformanceDynamicContext class >> initialize [
	"Boot phase (Smalltalk bootstrapClasses): the binding is created in shared storage."
	Current := DynamicBinding default: #unbound
]

{ #category : #'instance creation' }
ConformanceDynamicContext class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
ConformanceDynamicContext class >> current [
	"The shared DynamicBinding, created at boot with the default #unbound."
	^ Current
]
