"I am signalled by invokeRestart:, invokeRestart:with: and invokeRestart:withArguments: when no
restart has the name, or the one that has it takes another number of arguments (spec §5.5.4). I am
signalled at the point of call, with nothing unwound, so that the handler may choose otherwise."
Class {
	#name : #RestartSelectionError,
	#superclass : #Error,
	#instVars : [ 'restartName' ],
	#escapeSchema : { #tag : #RestartSelectionError, #delivery : #typed, #fields : { #messageText : #immutableText, #restartName : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #signalling }
RestartSelectionError class >> signalFor: aName taking: parameterCount given: argumentCount [
	"parameterCount is nil when there is no restart aName."
	^ self new
		setRestartName: aName;
		signal: (parameterCount isNil
			ifTrue: [ 'no restart ' , aName printString , ' is visible to the signal' ]
			ifFalse: [ 'the restart ' , aName printString , ' takes ' , parameterCount printString
				, ' argument(s), not ' , argumentCount printString ])
]

{ #category : #initialization }
RestartSelectionError >> setRestartName: aName [
	restartName := aName
]

{ #category : #accessing }
RestartSelectionError >> restartName [
	"The name that was asked for."
	^ restartName
]
