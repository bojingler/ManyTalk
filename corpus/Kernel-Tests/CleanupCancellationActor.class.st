"The behaviour of CleanupCancellationTest's actor: a turn whose cancellation's cleanup fails, with a
handler in the turn that is not asked."
Class {
	#name : #CleanupCancellationActor,
	#superclass : #IdentityObject,
	#category : 'Kernel-Tests'
}

{ #category : #turns }
CleanupCancellationActor >> handleIn: aLog [
	"Request the turn's own cancellation, through the capability the test hands over in aLog."
	CleanupCancellationTest startIn: aLog.
	[ [ CleanupCancellationTest cancelIn: aLog ] ensure: [
		CleanupCancellationTest note: 2 in: aLog.
		Error signal: 'the turn' ] ]
			on: Error do: [ :e | CleanupCancellationTest note: 5 in: aLog. e return: nil ].
	CleanupCancellationTest note: 4 in: aLog
]

{ #category : #turns }
CleanupCancellationActor >> next [
	^ #next
]
