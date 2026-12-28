"Fixture of mt-interp's tests/executor.rs: an actor that answers what has arrived in a request."
Class {
	#name : #ActorTestEcho,
	#superclass : #ActorTestRecorder,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ActorTestEcho >> take: first and: second [
	^ first printString , ' ' , ([ (second at: 1) printString ] on: Error do: [ :e | e return: e class name asString ])
]
