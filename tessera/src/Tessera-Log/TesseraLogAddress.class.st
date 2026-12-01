"I am where a home replica finds its group's log when that log is not TM1's one-replica TesseraLocalLog actor: a value, so that I cross to the home's actor, which asks me for its port (newPort) in its own turn — a port is an identity object of the home. My subclasses name a log of their kind (TesseraWorldAddress: a voter of a simulated group)."
Class {
	#name : #TesseraLogAddress,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Tessera-Log'
}

{ #category : #ports }
TesseraLogAddress >> newPort [
	"The port a home replica reaches its log through."
	^ self subclassResponsibility
]
