"I am signalled by an exact division by zero (Integer or Fraction arithmetic) and, since slice
WS-L1a, by an integer quotient or remainder (//, \\, quo:, rem:) whose divisor is zero, a float
zero included, as Pharo and VisualWorks signal it (ANSI §5.6.2.5, §5.6.2.9, §5.6.2.26,
§5.6.2.30). Float division / never signals me: it answers an infinity or NaN, the continuation
value ANSI allows. dividend is the receiver of the failed division. I am resumable, as ANSI's
<ZeroDivide> and Pharo's ArithmeticError are: a handler may resume: with the division's value.
Where nobody in the process handles me, my #resume is on offer outside it, for any #scalar: a number,
a Character, nil, true or false (spec §19.12.3). An answer plan gives the division its value,
AnswerPlan on: ZeroDivide choose: #resume with: { 0 }, and a supervised child waits at the division
for an answer. Whoever creates a supervised child must wait on it, since it may wait for them
(BlockClosure >> futureSupervised). A subclass of mine declares its own #resumption, or offers none.
Restricted and broader Level 0 are unchanged by it: every signal ends a speculative attempt
whatever isResumable answers (§25.4), and the handler runs outside it."
Class {
	#name : #ZeroDivide,
	#superclass : #Error,
	#instVars : [ 'dividend' ],
	#escapeSchema : { #tag : #ZeroDivide, #delivery : #typed, #resumption : #scalar, #fields : { #messageText : #immutableText, #dividend : #completedValue }, #omitting : { #signalContext : nil } },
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
	^ messageText ifNil: [ 'division by zero' ]
]

{ #category : #testing }
ZeroDivide >> isResumable [
	"ANSI's <ZeroDivide> and Pharo's ArithmeticError are resumable (slice WS-L1a)."
	^ true
]
