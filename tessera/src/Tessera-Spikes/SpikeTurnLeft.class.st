"Spike (a) of TM0: the exception by which a home's turn leaves its transaction on purpose. Its escape schema declares the encoded change (diff) and the encoded result as #immutableBytes, so that the typed reconstruction outside the aborted attempt carries them, while the attempt's writes are rolled back (Foundation §18.2, §19.11; ADR-016). Whether that holds for a payload of 1 MiB, and inside an actor's turn, is what SpikeTurnTest checks."
Class {
	#name : #SpikeTurnLeft,
	#superclass : #Error,
	#instVars : [ 'diff', 'result' ],
	#escapeSchema : { #tag : #SpikeTurnLeft, #delivery : #typed, #fields : { #messageText : #immutableText, #diff : #immutableBytes, #result : #immutableBytes }, #omitting : { #signalContext : nil } },
	#category : 'Tessera-Spikes'
}

{ #category : #'instance creation' }
SpikeTurnLeft class >> diff: aByteArray result: anotherByteArray [
	^ self new setDiff: aByteArray result: anotherByteArray
]

{ #category : #accessing }
SpikeTurnLeft >> diff [
	^ diff
]

{ #category : #accessing }
SpikeTurnLeft >> result [
	^ result
]

{ #category : #initialization }
SpikeTurnLeft >> setDiff: aByteArray result: anotherByteArray [
	diff := aByteArray.
	result := anotherByteArray
]
