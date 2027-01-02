"Where the variables of an activation lie that its blocks use (ADR-005): the runtime makes me when a method or a block makes a block, and when somebody asks
for the Context of the activation. I outlive it as long as one of its blocks does. No program gets one of me: a closure holds me where no reflection
looks, and thisContext answers a Context, which shows the activation while it runs and keeps nothing of it (spec §28.1)."
Class {
	#name : #VariableEnvironment,
	#superclass : #IdentityObject,
	#category : 'Kernel-Processes'
}

{ #category : #'instance creation' }
VariableEnvironment class >> new [
	^ self shouldNotImplement
]
