"Fixture of ConformanceWithheldFailureTest (F-34.3-865, F-34.3-866; spec §19.11): a failure whose schema exports its
text and, as bounded causal information (§19.11.9), its nearest cause. No schema names cause as a field: the runtime
handles it, so a cause is optional for every class, and a missing one never changes the kind of the delivery."
Class {
	#name : #ConformanceToldFailure,
	#superclass : #Error,
	#escapeSchema : { #tag : #Told, #delivery : #typed, #fields : { #messageText : #immutableText }, #causalLimit : 1 },
	#category : 'Conformance-Borrowing'
}

{ #category : #'instance creation' }
ConformanceToldFailure class >> text: aString cause: anException [
	^ self new messageText: aString; cause: anException; yourself
]
