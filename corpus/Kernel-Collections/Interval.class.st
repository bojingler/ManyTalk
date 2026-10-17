"I am the immutable arithmetic progression from start to stop in steps of step, a value with
three numeric fields: (1 to: 10) and (10 to: 1 by: -3). Two intervals are equal when their
fields are equal; derived sequences (collect:, select:, reversed, copyFrom:to:) are Arrays."
Class {
	#name : #Interval,
	#superclass : #ValueSequence,
	#kind : #value,
	#fields : [ #start, #stop, #step ],
	#constraints : { #start : #number, #stop : #number, #step : #number },
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
Interval class >> from: start to: stop [
	^ self from: start to: stop by: 1
]

{ #category : #'instance creation' }
Interval class >> from: start to: stop by: step [
	step isZero ifTrue: [ ^ self error: 'step must not be zero' ].
	^ self basicNew setFrom: start to: stop by: step; complete
]

{ #category : #initialization }
Interval >> setFrom: aStart to: aStop by: aStep [
	start := aStart.
	stop := aStop.
	step := aStep
]

{ #category : #accessing }
Interval >> start [
	^ start
]

{ #category : #accessing }
Interval >> stop [
	^ stop
]

{ #category : #accessing }
Interval >> step [
	^ step
]

{ #category : #accessing }
Interval >> size [
	step > 0
		ifTrue: [ stop < start ifTrue: [ ^ 0 ]. ^ (stop - start) // step + 1 ]
		ifFalse: [ start < stop ifTrue: [ ^ 0 ]. ^ (start - stop) // step negated + 1 ]
]

{ #category : #accessing }
Interval >> at: index [
	(index between: 1 and: self size) ifFalse: [ ^ SubscriptOutOfBounds signalFor: index ].
	^ start + (step * (index - 1))
]

{ #category : #accessing }
Interval >> first [
	^ start
]

{ #category : #accessing }
Interval >> last [
	^ start + (step * (self size - 1))
]

{ #category : #enumerating }
Interval >> do: aBlock [
	| var value |
	value := start.
	step > 0
		ifTrue: [ [ value <= stop ] whileTrue: [ aBlock value: value. value := value + step ] ]
		ifFalse: [ [ value >= stop ] whileTrue: [ aBlock value: value. value := value + step ] ]
]

{ #category : #printing }
Interval >> printOn: aStream [
	aStream nextPut: $(; print: start; nextPutAll: ' to: '; print: stop.
	step = 1 ifFalse: [ aStream nextPutAll: ' by: '; print: step ].
	aStream nextPut: $)
]
