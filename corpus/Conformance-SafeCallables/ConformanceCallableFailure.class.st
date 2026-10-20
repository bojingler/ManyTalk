"Fixture (F-34.3-156): a typed failure carrying one safe callable as a #survivingReference payload.
At a transaction's abort boundary the reference survives only when the callable exists outside
the aborted attempt (§19.4, §6.9.10): a handle allocated in the attempt makes the export
descriptive, whatever its template (ADR-019 L.3)."
Class {
	#name : #ConformanceCallableFailure,
	#superclass : #Error,
	#instVars : [ 'callable' ],
	#escapeSchema : { #tag : #ConformanceCallableFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #callable : #survivingReference }, #omitting : { #signalContext : nil } },
	#category : 'Conformance-SafeCallables'
}

{ #category : #initialization }
ConformanceCallableFailure >> setCallable: aSafeCallable [
	callable := aSafeCallable
]

{ #category : #accessing }
ConformanceCallableFailure >> callable [
	^ callable
]
