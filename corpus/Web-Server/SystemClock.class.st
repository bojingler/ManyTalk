"The clocks of the host, read through mt-net primitives (PRIMITIVES.md). Reading a clock is an external input (an external effect in the terms of section 30.1); sleeping is a suspension. Milliseconds throughout. The monotonic clock counts from an arbitrary origin and never goes backwards; the wall clock counts from the Unix epoch and may jump."
Class {
	#name : #SystemClock,
	#superclass : #Object,
	#category : 'Web-Server'
}

{ #category : #primitives }
SystemClock class >> monotonicMillis [
	"Milliseconds on the monotonic clock."
	<primitive: #clockMonotonicMillis>
	^ self error: 'the monotonic clock is unavailable'
]

{ #category : #primitives }
SystemClock class >> wallMillis [
	"Milliseconds since 1970-01-01T00:00:00Z."
	<primitive: #clockWallMillis>
	^ self error: 'the wall clock is unavailable'
]

{ #category : #primitives }
SystemClock class >> sleepMillis: milliseconds [
	"Suspend the calling process for the given time."
	<primitive: #clockSleepMillis:>
	^ self error: 'sleeping is unavailable'
]
