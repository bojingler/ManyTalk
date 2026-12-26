"A fixture of Tessera-Homes-Tests: a Warning whose default action does what its message text says: it fails, asks for an effect, warns again, resumes the signal, chooses its restart, enqueues, or answers."
Class {
	#name : #TesseraFussyWarning,
	#superclass : #Warning,
	#category : 'Tessera-Homes-Tests'
}

{ #category : #handling }
TesseraFussyWarning >> defaultAction [
	messageText = 'fail' ifTrue: [ ^ Error signal: 'the default action failed' ].
	messageText = 'read the clock' ifTrue: [ ^ SystemClock monotonicMillis ].
	messageText = 'warn' ifTrue: [ ^ self class new signal: 'fail' ].
	messageText = 'warn and answer' ifTrue: [ ^ self class new signal: 'answer' ].
	messageText = 'enqueue' ifTrue: [ ^ TesseraOutbox enqueue: 'few left' ].
	messageText = 'resume' ifTrue: [ ^ self resume: 5 ].
	messageText = 'choose' ifTrue: [ ^ self invokeRestart: #resume with: 6 ].
	^ #answered
]
