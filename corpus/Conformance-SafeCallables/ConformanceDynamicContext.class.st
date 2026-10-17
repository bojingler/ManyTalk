"Fixture: a DynamicBinding reachable through a global (this class), never through a capture: a
safe callable may not capture process-owned mutable storage, but global access is ordinary
shared managed-memory access (§6.9.8). The binding is created by the first process that asks and
defaults to #unbound; SafeCallableTest rebinds it with value:during: around an invocation to
show that the invocation sees the invoking process's dynamic bindings (§6.9.5, F-34.3-151). I
have no instances."
Class {
	#name : #ConformanceDynamicContext,
	#superclass : #IdentityObject,
	#classVars : [ 'Current' ],
	#category : 'Conformance-SafeCallables'
}

{ #category : #'instance creation' }
ConformanceDynamicContext class >> new [
	^ self shouldNotImplement
]

{ #category : #accessing }
ConformanceDynamicContext class >> current [
	"The shared DynamicBinding, created on first use with the default #unbound."
	^ Current ifNil: [ Current := DynamicBinding default: #unbound ]
]
