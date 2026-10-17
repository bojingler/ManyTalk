"I am signalled by an exact division by zero (Integer or Fraction arithmetic). Float division never signals me: it answers an infinity or NaN. dividend is the receiver of the failed division."
Class {
	#name : #ZeroDivide,
	#superclass : #Error,
	#instVars : [ 'dividend' ],
	#escapeSchema : { #tag : #ZeroDivide, #delivery : #typed, #fields : { #messageText : #immutableText, #dividend : #completedValue }, #omitting : { #signalContext : nil } },
	#category : 'Kernel-Exceptions'
}

{ #category : #'instance creation' }
ZeroDivide class >> dividend: aNumber [
	^ self new setDividend: aNumber
]

{ #category : #initialization }
ZeroDivide >> setDividend: aNumber [
	dividend := aNumber
]

{ #category : #accessing }
ZeroDivide >> dividend [
	^ dividend
]

{ #category : #accessing }
ZeroDivide >> description [
	^ 'division by zero'
]
